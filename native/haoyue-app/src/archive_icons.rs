//! 压缩包图标关联：用户级（HKCU）把 .7z/.zip 的图标指向随包分发的 archive.ico。
//!
//! 图标关联策略：只写 `HKCU\Software\Classes`，不需要管理员；
//! 系统已有该扩展名关联（HKCR 默认值或用户选择过打开方式）时绝不覆盖；
//! 接管前备份原默认值，随时可精确还原；不注册打开方式，双击行为不变。

use std::path::PathBuf;
use std::process::Command;

/// 允许接管的扩展名。
const ALLOWED: &[&str] = &["7z", "zip"];
/// 我们创建的 ProgID 前缀。
const PROGID: &str = "ZunhongArchive";
/// 备份值名。
const BACKUP_VALUE: &str = "ZunhongBackup";

/// 单个扩展名的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconState {
    /// 已被本程序接管
    Ours,
    /// 完全无关联，可以接管
    Available,
    /// 系统已有其他关联，保持不动
    Associated,
    /// 用户主动选择过打开方式，保持不动
    UserChoice,
}

impl IconState {
    pub fn label(self) -> &'static str {
        match self {
            IconState::Ours => "已关联",
            IconState::Available => "未关联",
            IconState::Associated => "已被其他程序关联",
            IconState::UserChoice => "用户已选择打开方式",
        }
    }
}

/// 各扩展名当前状态。
pub fn states() -> Vec<(&'static str, IconState)> {
    ALLOWED.iter().map(|e| (*e, probe(e))).collect()
}

fn probe(ext: &str) -> IconState {
    if reg_ok(&["query", &progid_key(ext)]) {
        return IconState::Ours;
    }
    let user_choice = format!(
        "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{ext}\\UserChoice"
    );
    if reg_ok(&["query", &user_choice, "/v", "ProgId"]) {
        return IconState::UserChoice;
    }
    if let Ok(out) = reg(&["query", &format!("HKCR\\.{ext}"), "/ve"]) {
        if !default_value(&out).is_empty() {
            return IconState::Associated;
        }
    }
    IconState::Available
}

/// 接管图标，返回可读结果（跳过的扩展名会说明原因）。
pub fn apply() -> Result<String, String> {
    let icon = ensure_icon()?;
    let icon_value = format!("\"{}\",0", icon.display());
    let mut done = Vec::new();
    let mut skipped = Vec::new();
    for ext in ALLOWED {
        match probe(ext) {
            IconState::Ours => {
                // 已接管：只刷新图标值（图标文件可能换了版本）
                reg(&[
                    "add",
                    &format!("{}\\DefaultIcon", progid_key(ext)),
                    "/ve",
                    "/d",
                    &icon_value,
                    "/f",
                ])?;
            }
            IconState::Available => {
                let original = reg(&["query", &format!("HKCU\\Software\\Classes\\.{ext}"), "/ve"])
                    .map(|o| default_value(&o))
                    .unwrap_or_default();
                let backup = if original.is_empty() {
                    "EMPTY".to_owned()
                } else {
                    original
                };
                let name = match *ext {
                    "7z" => "7z 压缩包（浩玥工具箱）",
                    _ => "ZIP 压缩包（浩玥工具箱）",
                };
                reg(&["add", &progid_key(ext), "/ve", "/d", name, "/f"])?;
                reg(&[
                    "add",
                    &format!("{}\\DefaultIcon", progid_key(ext)),
                    "/ve",
                    "/d",
                    &icon_value,
                    "/f",
                ])?;
                reg(&[
                    "add",
                    &progid_key(ext),
                    "/v",
                    BACKUP_VALUE,
                    "/d",
                    &backup,
                    "/f",
                ])?;
                reg(&[
                    "add",
                    &format!("HKCU\\Software\\Classes\\.{ext}"),
                    "/ve",
                    "/d",
                    &format!("{PROGID}.{ext}"),
                    "/f",
                ])?;
            }
            other => skipped.push(format!(".{ext}（{}）", other.label())),
        }
        done.push(*ext);
    }
    refresh_shell();
    if skipped.is_empty() {
        Ok(format!("已关联 .{} 图标", done.join(" / .")))
    } else {
        Ok(format!(
            "已处理 .{}；跳过 {}，未覆盖既有系统关联",
            done.join(" / ."),
            skipped.join("、")
        ))
    }
}

/// 还原为接管前的状态。
pub fn restore() -> Result<String, String> {
    let mut restored = Vec::new();
    for ext in ALLOWED {
        if !reg_ok(&["query", &progid_key(ext)]) {
            continue;
        }
        let backup = reg(&["query", &progid_key(ext), "/v", BACKUP_VALUE])
            .map(|o| default_value(&o))
            .unwrap_or_default();
        let ext_key = format!("HKCU\\Software\\Classes\\.{ext}");
        if backup.is_empty() || backup == "EMPTY" {
            let _ = reg(&["delete", &ext_key, "/ve", "/f"]);
        } else {
            reg(&["add", &ext_key, "/ve", "/d", &backup, "/f"])?;
        }
        reg(&["delete", &progid_key(ext), "/f"])?;
        restored.push(*ext);
    }
    refresh_shell();
    if restored.is_empty() {
        Ok("没有需要还原的关联".to_owned())
    } else {
        Ok(format!("已还原 .{} 的图标关联", restored.join(" / .")))
    }
}

fn progid_key(ext: &str) -> String {
    format!("HKCU\\Software\\Classes\\{PROGID}.{ext}")
}

/// 把图标复制到数据目录（安装目录可能被覆盖或只读，便携版更是临时目录）。
fn ensure_icon() -> Result<PathBuf, String> {
    let src = crate::assets::resource("archive.ico").ok_or("缺少压缩包图标资源 archive.ico")?;
    let dest = crate::state::data_dir().join("archive.ico");
    if let Ok(a) = std::fs::read(&src) {
        let same = std::fs::read(&dest).map(|b| b == a).unwrap_or(false);
        if !same {
            std::fs::create_dir_all(crate::state::data_dir()).ok();
            std::fs::write(&dest, a).map_err(|e| format!("写出图标失败：{e}"))?;
        }
    }
    Ok(dest)
}

/// 取 `reg query` 输出中最后一个 `REG_SZ` 之后的值。
fn default_value(out: &str) -> String {
    for line in out.lines().rev() {
        if let Some(pos) = line.find("REG_SZ") {
            return line[pos + "REG_SZ".len()..].trim().to_owned();
        }
    }
    String::new()
}

fn reg_ok(args: &[&str]) -> bool {
    reg(args).is_ok()
}

fn reg(args: &[&str]) -> Result<String, String> {
    let exe = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("reg.exe"))
        .unwrap_or_else(|| PathBuf::from("reg.exe"));
    let mut cmd = Command::new(exe);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("无法执行 reg：{e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// 刷新资源管理器图标缓存（失败不影响功能，重开窗口同样生效）。
fn refresh_shell() {
    let exe = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("ie4uinit.exe"))
        .unwrap_or_else(|| PathBuf::from("ie4uinit.exe"));
    let mut cmd = Command::new(exe);
    cmd.arg("-show");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析默认值() {
        let out = "\r\nHKEY_CLASSES_ROOT\\.7z\r\n    (默认)    REG_SZ    7-Zip.7z\r\n\r\n";
        assert_eq!(default_value(out), "7-Zip.7z");
        assert_eq!(default_value(""), "");
    }

    #[test]
    fn 状态查询不崩溃() {
        let list = states();
        assert_eq!(list.len(), 2);
    }
}
