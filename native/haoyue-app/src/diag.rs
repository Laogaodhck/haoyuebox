//! 诊断日志：异常落盘到 `%APPDATA%/浩玥工具箱/logs/app-YYYY-MM-DD.log`。
//!
//! 离线软件没有远程上报，日志是排障的最后手段：主进程 panic、渲染层报错、
//! 子进程异常都会落到这里；按天分文件并只保留最近 10 份。

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const LOG_KEEP: usize = 10;

static LOCK: Mutex<()> = Mutex::new(());

/// 公历日期（年, 月, 日），由 Unix 天数换算。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 当前 UTC 时间戳 `YYYY-MM-DDTHH:MM:SSZ`。
pub fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn log_dir() -> PathBuf {
    crate::state::data_dir().join("logs")
}

/// 单行化：换行展平，防止伪造多行日志条目干扰排障。
fn flatten(s: &str) -> String {
    s.replace("\r\n", " ↵ ").replace(['\n', '\r'], " ↵ ")
}

/// 追加一条诊断日志（失败静默：如磁盘只读不阻断业务）。
pub fn log(kind: &str, detail: &str) {
    let _guard = LOCK.lock();
    let dir = log_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join(format!("app-{}.log", today()));
    let line = format!(
        "{} [{}] {}\n",
        now_iso(),
        kind,
        flatten(detail).chars().take(4000).collect::<String>()
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
    {
        let _ = f.write_all(line.as_bytes());
    }
    rotate(&dir);
}

fn rotate(dir: &PathBuf) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| {
                    n.starts_with("app-") && n.ends_with(".log") && n.len() == 18
                })
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    while files.len() > LOG_KEEP {
        let old = files.remove(0);
        let _ = std::fs::remove_file(old);
    }
}

/// 列出日志文件名（升序）。
pub fn list_logs() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(log_dir()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_owned()))
        .filter(|n| n.starts_with("app-") && n.ends_with(".log"))
        .collect();
    names.sort();
    names
}

/// 合并导出最近日志（上限 2MB），返回纯文本。
pub fn export_text(version: &str) -> String {
    let dir = log_dir();
    let files = list_logs();
    let mut out = String::new();
    out.push_str("浩玥工具箱 诊断日志\n");
    out.push_str(&format!("导出时间：{}\n", now_iso()));
    out.push_str(&format!("版本：v{}\n", version));
    out.push_str(&format!("平台：windows {}\n", std::env::consts::ARCH));
    out.push_str(&format!("日志目录：{}\n", dir.display()));
    out.push_str(&format!("日志文件：{} 个\n\n", files.len()));
    let mut total = 0usize;
    for name in &files {
        out.push_str(&format!("===== {} =====\n", name));
        let text = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        total += text.len();
        if total > 2 * 1024 * 1024 {
            out.push_str("（日志总长超过 2 MB，后续内容已截断）\n");
            break;
        }
        out.push_str(text.trim_end());
        out.push_str("\n\n");
    }
    if files.is_empty() {
        out.push_str("（暂无日志记录：应用尚未记录任何异常）\n");
    }
    out
}

/// 安装 panic 钩子：未捕获 panic 落盘，避免只弹一个无上下文的错误框。
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "未知 panic".to_owned());
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        log("panic", &format!("{} @ {}", payload, loc));
        default_hook(info);
    }));
}
