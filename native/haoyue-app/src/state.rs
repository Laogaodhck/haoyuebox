//! 设置持久化：`%APPDATA%/浩玥工具箱/settings.json`。
//!
//! 与 Electron 版一致地把用户数据放在 `%APPDATA%/浩玥工具箱`（升级/卸载不清除），
//! 首次启动若检测到旧品牌目录「尊泓工具箱」且新目录不存在，则整体迁移一次。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 主题模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Dark
    }
}

/// 首页卡片/模块标识（启动页记忆与路由共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    Home,
    Photo,
    Sheet,
    Batch,
    Docs,
    Archive,
    System,
}

impl Default for Module {
    fn default() -> Self {
        Module::Home
    }
}

/// 用户设置。字段缺省时按默认值补齐（旧版本配置向前兼容）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            start_module: Module::Home,
            start_home: true,
            photo_bg: "#ffffff".to_owned(),
            photo_spec: "1inch".to_owned(),
            printer: String::new(),
            export_format: "jpg".to_owned(),
            nav_collapsed: false,
            pane_width: 0.0,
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
        crate::diag::log("migrate", "已从旧版目录迁移用户数据：尊泓工具箱 → 浩玥工具箱");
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

impl Settings {
    /// 读取设置；文件缺失或损坏时回退默认值（同时写回一份，便于用户手工修正）。
    pub fn load() -> Self {
        match std::fs::read_to_string(settings_path()) {
            Ok(text) => {
                // 兼容带 UTF-8 BOM 的设置文件（旧版 Electron 端写出的文件带 BOM，serde_json 无法解析）
                let cleaned = text.trim_start_matches('\u{feff}');
                match serde_json::from_str(cleaned) {
                    Ok(s) => s,
                    Err(e) => {
                        crate::diag::log("settings", &format!("设置文件解析失败（{e}），已恢复默认"));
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

    /// 从指定备份文件读取设置（供「恢复设置」使用，格式非法时报错）。
    pub fn load_from(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("读取失败：{e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("不是有效的设置备份：{e}"))
    }

    /// 原子写入设置（先写临时文件再改名，避免断电留下半截 JSON）。
    pub fn save(&self) {
        let path = settings_path();
        let tmp = path.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string_pretty(self) {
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
    }
}
