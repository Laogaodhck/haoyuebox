//! Backend helpers for system tools: installed-app enumeration / uninstall command
//! parsing, and safe temp-directory scanning and cleanup.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// One installed application entry read from the Windows uninstall registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub uninstall: String,
    pub quiet_uninstall: String,
    pub install_location: String,
    pub size_kb: u64,
}

impl InstalledApp {
    pub fn size_text(&self) -> String {
        if self.size_kb == 0 {
            return "-".to_owned();
        }
        let mb = self.size_kb as f64 / 1024.0;
        if mb >= 1024.0 {
            format!("{:.2} GB", mb / 1024.0)
        } else if mb >= 10.0 {
            format!("{:.0} MB", mb)
        } else {
            format!("{:.1} MB", mb)
        }
    }
}

/// Split a Windows-style command line into (executable, arguments).
pub fn split_command_line(cmd: &str) -> (String, Vec<String>) {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has_token = false;
    for ch in cmd.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                has_token = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has_token {
                    parts.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        parts.push(cur);
    }
    if parts.is_empty() {
        return (String::new(), Vec::new());
    }
    let exe = parts.remove(0);
    (exe, parts)
}

/// Extract the first `{GUID}` from a command line.
pub fn extract_guid(cmd: &str) -> Option<String> {
    let start = cmd.find('{')?;
    let rel_end = cmd[start..].find('}')?;
    let guid = &cmd[start..start + rel_end + 1];
    if guid.len() > 8 {
        Some(guid.to_owned())
    } else {
        None
    }
}

/// Build the uninstall command; MSI products are normalized from `/I` to `/X`.
pub fn uninstall_command(app: &InstalledApp) -> Option<(String, Vec<String>)> {
    let raw = if !app.uninstall.trim().is_empty() {
        app.uninstall.trim()
    } else {
        app.quiet_uninstall.trim()
    };
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("msiexec") {
        if let Some(guid) = extract_guid(raw) {
            return Some(("msiexec.exe".to_owned(), vec!["/X".to_owned(), guid]));
        }
    }
    let (exe, args) = split_command_line(raw);
    if exe.is_empty() {
        None
    } else {
        Some((exe, args))
    }
}

/// Launch the uninstaller process (Windows will show UAC / vendor wizard as needed).
pub fn launch_uninstall(app: &InstalledApp) -> Result<(), String> {
    let (exe, args) = uninstall_command(app).ok_or("该软件没有提供卸载命令")?;
    spawn_detached(&exe, &args).map_err(|e| format!("启动卸载程序失败：{e}"))
}

#[cfg(windows)]
fn spawn_detached(exe: &str, args: &[String]) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::process::Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

#[cfg(not(windows))]
fn spawn_detached(exe: &str, args: &[String]) -> std::io::Result<()> {
    std::process::Command::new(exe)
        .args(args)
        .spawn()
        .map(|_| ())
}

#[cfg(windows)]
mod registry {
    use super::InstalledApp;
    use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ,
        REG_SZ, REG_VALUE_TYPE,
    };

    const BASE: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_key(root: HKEY, subkey: &str, view: u32) -> Option<HKEY> {
        let sub = wide(subkey);
        let mut hk: HKEY = std::ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ | view, &mut hk) };
        if rc == ERROR_SUCCESS {
            Some(hk)
        } else {
            None
        }
    }

    fn query_value(hk: HKEY, name: &str) -> Option<(u32, Vec<u8>)> {
        let wname = wide(name);
        let mut ty: REG_VALUE_TYPE = 0;
        let mut cb: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hk,
                wname.as_ptr(),
                std::ptr::null(),
                &mut ty,
                std::ptr::null_mut(),
                &mut cb,
            )
        };
        if rc != ERROR_SUCCESS || cb == 0 {
            return None;
        }
        let mut buf = vec![0u8; cb as usize];
        let mut cb2 = cb;
        let rc = unsafe {
            RegQueryValueExW(
                hk,
                wname.as_ptr(),
                std::ptr::null(),
                &mut ty,
                buf.as_mut_ptr(),
                &mut cb2,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        buf.truncate(cb2 as usize);
        Some((ty as u32, buf))
    }

    fn value_string(hk: HKEY, name: &str) -> Option<String> {
        let (ty, data) = query_value(hk, name)?;
        if ty != REG_SZ && ty != REG_EXPAND_SZ {
            return None;
        }
        let mut units: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        while units.last() == Some(&0) {
            units.pop();
        }
        if units.is_empty() {
            return None;
        }
        let s = String::from_utf16_lossy(&units);
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    }

    fn value_u32(hk: HKEY, name: &str) -> Option<u32> {
        let (ty, data) = query_value(hk, name)?;
        if ty != REG_DWORD || data.len() < 4 {
            return None;
        }
        Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }

    fn scan_root(root: HKEY, view: u32, out: &mut Vec<InstalledApp>) {
        let Some(base_hk) = open_key(root, BASE, view) else {
            return;
        };
        let mut index: u32 = 0;
        loop {
            let mut name_buf = [0u16; 256];
            let mut len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    base_hk,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            index += 1;
            if rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            if rc != ERROR_SUCCESS {
                continue;
            }
            let sub = String::from_utf16_lossy(&name_buf[..len as usize]);
            let path = format!("{BASE}\\{sub}");
            let Some(hk) = open_key(root, &path, view) else {
                continue;
            };
            let display = value_string(hk, "DisplayName");
            let sys_comp = value_u32(hk, "SystemComponent").unwrap_or(0);
            let parent = value_string(hk, "ParentKeyName");
            let uninstall = value_string(hk, "UninstallString").unwrap_or_default();
            let quiet = value_string(hk, "QuietUninstallString").unwrap_or_default();
            let publisher = value_string(hk, "Publisher").unwrap_or_default();
            let version = value_string(hk, "DisplayVersion").unwrap_or_default();
            let location = value_string(hk, "InstallLocation").unwrap_or_default();
            let size_kb = value_u32(hk, "EstimatedSize").unwrap_or(0) as u64;
            let _ = unsafe { RegCloseKey(hk) };
            let Some(name) = display else { continue };
            if sys_comp == 1 || parent.is_some() {
                continue;
            }
            if uninstall.is_empty() && quiet.is_empty() {
                continue;
            }
            out.push(InstalledApp {
                name,
                version,
                publisher,
                uninstall,
                quiet_uninstall: quiet,
                install_location: location,
                size_kb,
            });
        }
        let _ = unsafe { RegCloseKey(base_hk) };
    }

    /// Read `AppsUseLightTheme` from the personalization key (true = light).
    pub fn apps_use_light_theme() -> Option<bool> {
        let hk = open_key(
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            0,
        )?;
        let v = value_u32(hk, "AppsUseLightTheme");
        let _ = unsafe { RegCloseKey(hk) };
        v.map(|n| n != 0)
    }

    pub fn list() -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        scan_root(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, &mut apps);
        scan_root(HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, &mut apps);
        scan_root(HKEY_CURRENT_USER, 0, &mut apps);
        apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.version.cmp(&b.version))
        });
        apps.dedup_by(|a, b| {
            a.name == b.name && a.version == b.version && a.uninstall == b.uninstall
        });
        apps
    }
}

/// List installed applications on this machine (sorted by name).
pub fn list_installed() -> Vec<InstalledApp> {
    #[cfg(windows)]
    {
        registry::list()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Whether Windows is currently configured with a dark app theme.
pub fn system_is_dark() -> Option<bool> {
    #[cfg(windows)]
    {
        registry::apps_use_light_theme().map(|light| !light)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// One category of temporary junk directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JunkTarget {
    pub key: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub dirs: Vec<PathBuf>,
}

/// Scan / cleanup statistics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JunkStats {
    pub files: usize,
    pub bytes: u64,
}

impl JunkStats {
    pub fn size_text(&self) -> String {
        let b = self.bytes as f64;
        if b >= 1024.0 * 1024.0 * 1024.0 {
            format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
        } else if b >= 1024.0 * 1024.0 {
            format!("{:.1} MB", b / (1024.0 * 1024.0))
        } else if b >= 1024.0 {
            format!("{:.1} KB", b / 1024.0)
        } else {
            format!("{:.0} B", b)
        }
    }
}

/// Enumerate safe-to-clean junk directories (explicit temp/report folders only).
pub fn junk_targets() -> Vec<JunkTarget> {
    let mut list: Vec<JunkTarget> = Vec::new();
    if let Some(temp) = std::env::var_os("TEMP").map(PathBuf::from) {
        list.push(JunkTarget {
            key: "user_temp",
            name: "用户临时文件",
            desc: "%TEMP% 目录下的临时文件（正在使用或近期修改的自动跳过）",
            dirs: vec![temp],
        });
    }
    if let Some(win) = std::env::var_os("WINDIR").map(PathBuf::from) {
        list.push(JunkTarget {
            key: "windows_temp",
            name: "系统临时文件",
            desc: "C:\\Windows\\Temp 目录下的临时文件",
            dirs: vec![win.join("Temp")],
        });
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        list.push(JunkTarget {
            key: "crash_dumps",
            name: "崩溃转储",
            desc: "程序崩溃留下的 .dmp 转储文件",
            dirs: vec![local.join("CrashDumps")],
        });
    }
    if let Some(pd) = std::env::var_os("ProgramData").map(PathBuf::from) {
        let wer = pd.join("Microsoft").join("Windows").join("WER");
        list.push(JunkTarget {
            key: "wer_reports",
            name: "Windows 错误报告",
            desc: "程序错误报告归档与队列",
            dirs: vec![wer.join("ReportArchive"), wer.join("ReportQueue")],
        });
    }
    list
}

fn collect_files(dir: &Path, min_age: Duration, now: SystemTime, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect_files(&path, min_age, now, out);
        } else if ft.is_file() {
            let old_enough = meta
                .modified()
                .map(|m| now.duration_since(m).map(|d| d >= min_age).unwrap_or(false))
                .unwrap_or(false);
            if old_enough {
                out.push(path);
            }
        }
    }
}

/// Scan a junk category; only files older than `min_age_secs` are counted.
pub fn scan_junk(target: &JunkTarget, min_age_secs: u64) -> JunkStats {
    let now = SystemTime::now();
    let min_age = Duration::from_secs(min_age_secs);
    let mut files = Vec::new();
    for dir in &target.dirs {
        collect_files(dir, min_age, now, &mut files);
    }
    let bytes = files
        .iter()
        .filter_map(|p| std::fs::symlink_metadata(p).ok().map(|m| m.len()))
        .sum();
    JunkStats {
        files: files.len(),
        bytes,
    }
}

/// Delete files older than `min_age_secs` in a junk category.
/// Returns (success stats, skipped count for locked/unremovable files).
pub fn clean_junk(target: &JunkTarget, min_age_secs: u64) -> (JunkStats, usize) {
    let now = SystemTime::now();
    let min_age = Duration::from_secs(min_age_secs);
    let mut files = Vec::new();
    for dir in &target.dirs {
        collect_files(dir, min_age, now, &mut files);
    }
    let mut stats = JunkStats::default();
    let mut skipped: usize = 0;
    for path in &files {
        let size = std::fs::symlink_metadata(path)
            .map(|m| m.len())
            .unwrap_or(0);
        match std::fs::remove_file(path) {
            Ok(()) => {
                stats.files += 1;
                stats.bytes += size;
            }
            Err(_) => skipped += 1,
        }
    }
    (stats, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 卸载命令行解析并规范化msi() {
        let (exe, args) = split_command_line("\"C:\\Program Files\\App\\unins000.exe\" /SILENT");
        assert_eq!(exe, "C:\\Program Files\\App\\unins000.exe");
        assert_eq!(args, vec!["/SILENT"]);
        let msi = InstalledApp {
            uninstall: "MsiExec.exe /I{90160000-008C-0000-1000-0000000FF1CE}".to_owned(),
            ..Default::default()
        };
        let (exe, args) = uninstall_command(&msi).unwrap();
        assert_eq!(exe, "msiexec.exe");
        assert_eq!(args, vec!["/X", "{90160000-008C-0000-1000-0000000FF1CE}"]);
        let plain = InstalledApp {
            uninstall: "\"C:\\工具\\卸载.exe\" /quiet".to_owned(),
            ..Default::default()
        };
        let (exe, args) = uninstall_command(&plain).unwrap();
        assert_eq!(exe, "C:\\工具\\卸载.exe");
        assert_eq!(args, vec!["/quiet"]);
        assert!(uninstall_command(&InstalledApp::default()).is_none());
    }

    #[test]
    fn 临时文件只清理超龄文件() {
        let dir = std::env::temp_dir().join(format!("haoyue-junk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.tmp");
        let new = dir.join("new.tmp");
        std::fs::write(&old, b"12345").unwrap();
        std::fs::write(&new, b"67").unwrap();
        let file = std::fs::File::options().write(true).open(&old).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(7200))
            .unwrap();
        drop(file);
        let target = JunkTarget {
            key: "test",
            name: "测试",
            desc: "",
            dirs: vec![dir.clone()],
        };
        let scan = scan_junk(&target, 3600);
        assert_eq!(scan.files, 1);
        assert_eq!(scan.bytes, 5);
        let (freed, skipped) = clean_junk(&target, 3600);
        assert_eq!(freed.files, 1);
        assert_eq!(freed.bytes, 5);
        assert_eq!(skipped, 0);
        assert!(!old.exists());
        assert!(new.exists(), "近期修改的文件应保留");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
