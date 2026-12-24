//! 设置持久化：`%APPDATA%/浩玥工具箱/settings.json`。
//!
//! 用户数据放在 `%APPDATA%/浩玥工具箱`（升级/卸载不清除），
//! 首次启动若检测到旧品牌目录「尊泓工具箱」且新目录不存在，则整体迁移一次。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 主题模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    FollowSystem,
}

/// 首页卡片/模块标识（启动页记忆与路由共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    #[default]
    Home,
    Photo,
    Sheet,
    Batch,
    Docs,
    Archive,
    System,
}

/// 旧配置没有 schema_version 字段时视为 0（触发迁移）。
fn missing_schema_version() -> u32 {
    0
}

/// 缺省布尔开关默认开启（用于 `ui_scale_auto` 等）。
fn default_true() -> bool {
    true
}

/// 用户设置。字段缺省时按默认值补齐（旧版本配置向前兼容）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 设置结构版本（用于版本化迁移，缺省视为 0）
    #[serde(default = "missing_schema_version")]
    pub schema_version: u32,
    pub theme: ThemeMode,
    /// 上次使用的模块（「启动时回到首页」未勾选时作为启动页）
    pub start_module: Module,
    /// 启动时是否总是回到首页（默认 true；未勾选时停留在上次使用的模块）
    pub start_home: bool,
    /// 照片工具：换底色（#RRGGBB）
    pub photo_bg: String,
    /// 照片工具：最近使用的规格 id
    pub photo_spec: String,
    /// 打印：最近使用的打印机名
    pub printer: String,
    /// 导出：默认格式（jpg / png / webp）
    pub export_format: String,
    /// 主界面：左侧导航是否折叠
    pub nav_collapsed: bool,
    /// 各模块左参数栏宽度（可拖拽，像素；0 表示使用各视图默认值）
    pub pane_width: f32,
    /// 界面缩放倍率（0.8–1.4；自动模式下作为手动回退值）
    pub ui_scale: f32,
    /// 是否按显示器分辨率自动选择界面缩放（默认开启）
    #[serde(default = "default_true")]
    pub ui_scale_auto: bool,
    /// 上次窗口内容尺寸
    pub window_size: Option<[f32; 2]>,
    /// 上次窗口左上角位置
    pub window_pos: Option<[f32; 2]>,
    /// 上次关闭时是否最大化
    pub window_maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            theme: ThemeMode::Dark,
            start_module: Module::Home,
            start_home: true,
            photo_bg: "#ffffff".to_owned(),
            photo_spec: "1inch".to_owned(),
            printer: String::new(),
            export_format: "jpg".to_owned(),
            nav_collapsed: false,
            pane_width: 0.0,
            ui_scale: 1.0,
            ui_scale_auto: true,
            window_size: None,
            window_pos: None,
            window_maximized: false,
        }
    }
}

/// 用户数据目录 `%APPDATA%/浩玥工具箱`，缺失时创建。
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("浩玥工具箱");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// 旧品牌数据目录迁移（尊泓工具箱 → 浩玥工具箱），旧目录保留以支持回滚。
pub fn migrate_legacy_data() {
    let base = match std::env::var_os("APPDATA") {
        Some(v) => PathBuf::from(v),
        None => return,
    };
    let cur = base.join("浩玥工具箱");
    let legacy = base.join("尊泓工具箱");
    if cur.exists() || !legacy.exists() {
        return;
    }
    if copy_dir(&legacy, &cur).is_ok() {
        crate::diag::log(
            "migrate",
            "已从旧版目录迁移用户数据：尊泓工具箱 → 浩玥工具箱",
        );
    }
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// 当前设置结构版本（新增/变更字段时递增，并在 [`migrate`] 追加迁移步骤）。
pub const SCHEMA_VERSION: u32 = 3;

/// 将旧版本设置迁移到当前版本；返回（迁移后设置, 是否发生迁移）。
pub fn migrate(mut s: Settings) -> (Settings, bool) {
    let from = s.schema_version;
    if from >= SCHEMA_VERSION {
        s.schema_version = SCHEMA_VERSION;
        return (s, false);
    }
    // v0 -> v1：规范化历史遗留 / 手改产生的非法字段值
    if s.schema_version < 1 {
        if !matches!(s.export_format.as_str(), "jpg" | "png" | "webp") {
            s.export_format = "jpg".to_owned();
        }
        let bg_ok = s.photo_bg.len() == 7
            && s.photo_bg.starts_with('#')
            && s.photo_bg[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !bg_ok {
            s.photo_bg = "#ffffff".to_owned();
        }
        if !(0.0..=800.0).contains(&s.pane_width) {
            s.pane_width = 0.0;
        }
        s.schema_version = 1;
    }
    // v1 -> v2：界面缩放与窗口状态字段规范化
    if s.schema_version < 2 {
        if !(0.8..=1.4).contains(&s.ui_scale) {
            s.ui_scale = 1.0;
        }
        if let Some([w, h]) = s.window_size {
            if !(400.0..=10000.0).contains(&w) || !(300.0..=10000.0).contains(&h) {
                s.window_size = None;
            }
        }
        if let Some([x, y]) = s.window_pos {
            if !(-20000.0..=20000.0).contains(&x) || !(-20000.0..=20000.0).contains(&y) {
                s.window_pos = None;
            }
        }
        s.schema_version = 2;
    }
    // v2 -> v3：新增界面缩放自动模式；窗口几何由 egui 点换算为与本机 DPI 无关的逻辑点
    if s.schema_version < 3 {
        let z = s.ui_scale.clamp(0.8, 1.4);
        if (z - 1.0).abs() > 0.001 {
            if let Some([w, h]) = s.window_size {
                s.window_size = Some([(w * z).round(), (h * z).round()]);
            }
            if let Some([x, y]) = s.window_pos {
                s.window_pos = Some([(x * z).round(), (y * z).round()]);
            }
        }
        // 旧版默认 1.0 视为未手动设置缩放，升级后启用自动适配；显式改过缩放的保留手动值
        s.ui_scale_auto = (s.ui_scale - 1.0).abs() < 0.001;
        s.schema_version = 3;
    }
    (s, true)
}

fn timestamp_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn backups_dir() -> PathBuf {
    data_dir().join("backups")
}

fn write_backup_in(dir: &std::path::Path, prefix: &str, text: &str) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("{prefix}-{:013}.json", timestamp_millis()));
    std::fs::write(&path, text).ok()?;
    Some(path)
}

fn prune_backups_in(dir: &std::path::Path, prefix: &str, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let prefix_dash = format!("{prefix}-");
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(&prefix_dash) && n.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    if files.len() > keep {
        for p in &files[..files.len() - keep] {
            let _ = std::fs::remove_file(p);
        }
    }
}

impl Settings {
    /// 读取设置；元数据版本过旧时自动迁移；损坏时先备份再回退默认值。
    pub fn load() -> Self {
        match std::fs::read_to_string(settings_path()) {
            Ok(text) => {
                // 兼容带 UTF-8 BOM 的旧设置文件（serde_json 无法解析 BOM）
                let cleaned = text.trim_start_matches('\u{feff}');
                match serde_json::from_str::<Settings>(cleaned) {
                    Ok(raw) => {
                        let (s, migrated) = migrate(raw);
                        if migrated {
                            crate::diag::log(
                                "settings",
                                &format!("设置已迁移至 v{SCHEMA_VERSION}（旧文件自动备份）"),
                            );
                            s.save();
                        }
                        s
                    }
                    Err(e) => {
                        let dir = backups_dir();
                        match write_backup_in(&dir, "corrupt", &text) {
                            Some(p) => crate::diag::log(
                                "settings",
                                &format!(
                                    "设置文件解析失败（{e}），原文件已备份到 {} 并恢复默认",
                                    p.display()
                                ),
                            ),
                            None => crate::diag::log(
                                "settings",
                                &format!("设置文件解析失败（{e}），已恢复默认"),
                            ),
                        }
                        let s = Self::default();
                        s.save();
                        s
                    }
                }
            }
            Err(_) => {
                let s = Self::default();
                s.save();
                s
            }
        }
    }

    /// 从指定备份文件读取设置（供「恢复设置」使用，格式非法时报错；旧版本自动迁移）。
    pub fn load_from(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("读取失败：{e}"))?;
        let raw: Settings = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("不是有效的设置备份：{e}"))?;
        let (s, _) = migrate(raw);
        Ok(s)
    }

    /// 原子写入设置（先写临时文件再改名）；覆盖前把旧内容备份到 `backups/`（保留最近 3 份）。
    pub fn save(&self) {
        let path = settings_path();
        let tmp = path.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Ok(prev) = std::fs::read_to_string(&path) {
                if !prev.trim().is_empty() && prev != text {
                    let dir = backups_dir();
                    if write_backup_in(&dir, "settings", &prev).is_some() {
                        prune_backups_in(&dir, "settings", 3);
                    }
                }
            }
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 旧配置缺字段可向前兼容() {
        let s: Settings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(s.theme, ThemeMode::Light);
        assert_eq!(s.export_format, "jpg");
        // 缺 schema_version 的旧文件在读取时会被标记为 0
        assert_eq!(s.schema_version, 0);
    }

    #[test]
    fn 旧配置迁移修正非法字段并升版本() {
        let raw: Settings = serde_json::from_str(
            r##"{"theme":"light","export_format":"bmp","photo_bg":"red","pane_width":9999}"##,
        )
        .unwrap();
        let (s, migrated) = migrate(raw);
        assert!(migrated);
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        assert_eq!(s.export_format, "jpg");
        assert_eq!(s.photo_bg, "#ffffff");
        assert_eq!(s.pane_width, 0.0);
        // 已是当前版本时不重复迁移
        let (again, changed) = migrate(s.clone());
        assert!(!changed);
        assert_eq!(again.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn 窗口与缩放字段迁移规范化() {
        let raw: Settings = serde_json::from_str(
            r#"{"schema_version":1,"ui_scale":99.0,"window_size":[10,10],"window_pos":[99999,0]}"#,
        )
        .unwrap();
        let (s, migrated) = migrate(raw);
        assert!(migrated);
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        assert_eq!(s.ui_scale, 1.0);
        assert!(s.window_size.is_none());
        assert!(s.window_pos.is_none());
        assert!(s.ui_scale_auto);
    }

    #[test]
    fn 自动缩放迁移与窗口几何换算() {
        // v2 手动缩放 1.2 + 旧窗口尺寸（egui 点）→ 逻辑点放大 1.2 倍，保持手动模式
        let raw: Settings = serde_json::from_str(
            r#"{"schema_version":2,"ui_scale":1.2,"window_size":[1000,700],"window_pos":[100,50]}"#,
        )
        .unwrap();
        let (s, migrated) = migrate(raw);
        assert!(migrated);
        assert_eq!(s.schema_version, 3);
        assert!(!s.ui_scale_auto);
        assert_eq!(s.ui_scale, 1.2);
        assert_eq!(s.window_size, Some([1200.0, 840.0]));
        assert_eq!(s.window_pos, Some([120.0, 60.0]));

        // v2 默认 1.0 → 升级后启用自动缩放
        let raw: Settings = serde_json::from_str(r#"{"schema_version":2,"ui_scale":1.0}"#).unwrap();
        let (s, _) = migrate(raw);
        assert!(s.ui_scale_auto);
        assert_eq!(s.schema_version, 3);
    }

    #[test]
    fn 备份目录只保留最近三份() {
        let dir = std::env::temp_dir().join(format!("haoyue-state-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for i in 0..5 {
            let p = dir.join(format!("settings-{:013}.json", 1000 + i));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&p, format!("{{\"n\":{i}}}")).unwrap();
        }
        prune_backups_in(&dir, "settings", 3);
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names
            .iter()
            .all(|n| n.contains("1002") || n.contains("1003") || n.contains("1004")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
