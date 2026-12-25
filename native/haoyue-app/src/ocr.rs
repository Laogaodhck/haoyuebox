//! OCR：调用 RapidOCR-json 子进程（PaddleOCR-json 管道协议）。
//!
//! 启动后 stdout 输出 `OCR init completed.` 表示模型就绪；识别时向 stdin
//! 写一行 `{"image_base64":"…"}`，再读一行 JSON：
//! `{code, data:[{text, score, box}]}`，`code=100` 成功、`101` 无文字。

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

/// 一行识别结果（坐标与置信度保留给后续版面还原用）。
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct OcrLine {
    pub text: String,
    pub score: f32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct Ocr {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

const DET: &str = "ch_PP-OCRv3_det_infer.onnx";
const CLS: &str = "ch_ppocr_mobile_v2.0_cls_infer.onnx";

/// 按需下载的引擎精简包版本（Release 资产 `haoyue-ocr-engine-2.1.5.zip`）。
pub const ENGINE_VERSION: &str = "2.1.5";
const ENGINE_ASSET: &str = "haoyue-ocr-engine-2.1.5.zip";
const ENGINE_RELEASE_TAG: &str = "ocr-engine-2.1.5";
const DEFAULT_ENGINE_URL: &str = "https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip";
/// GitHub 直连不可达时的镜像回退（只加前缀，不改包内容）。
const ENGINE_MIRRORS: &[&str] = &["https://gh-proxy.com/", "https://ghproxy.net/"];
/// 精简包必须包含的文件。
const NEEDED_FILES: &[&str] = &[
    "RapidOCR-json.exe",
    "LICENSE",
    "models/configs.txt",
    "models/ch_PP-OCRv3_det_infer.onnx",
    "models/ch_ppocr_mobile_v2.0_cls_infer.onnx",
    "models/rec_ch_PP-OCRv4_infer.onnx",
    "models/dict_chinese.txt",
    "models/rec_en_PP-OCRv3_infer.onnx",
    "models/dict_en.txt",
];

/// 引擎安装根目录（`%APPDATA%/浩玥工具箱/ocr-engine`，可用环境变量覆盖）。
pub fn engine_root() -> PathBuf {
    if let Ok(v) = std::env::var("HAOYUE_OCR_ENGINE_DIR") {
        if !v.trim().is_empty() {
            return PathBuf::from(v);
        }
    }
    crate::state::data_dir().join("ocr-engine")
}

/// 下载引擎解压后的目录（根目录下的 umi-ocr）。
pub fn downloaded_engine_dir() -> PathBuf {
    engine_root().join("umi-ocr")
}

fn engine_urls() -> Vec<String> {
    if let Ok(v) = std::env::var("HAOYUE_OCR_ENGINE_URL") {
        if !v.trim().is_empty() {
            return vec![v];
        }
    }
    let mut out = vec![DEFAULT_ENGINE_URL.to_owned()];
    for m in ENGINE_MIRRORS {
        out.push(format!("{m}{DEFAULT_ENGINE_URL}"));
    }
    out
}

fn engine_files_ok(dir: &std::path::Path) -> bool {
    NEEDED_FILES.iter().all(|rel| dir.join(rel).is_file())
}

/// 启动 RapidOCR-json 的参数列表。
///
/// **必须用相对路径**（配合 `current_dir` 设为引擎目录）：RapidOCR-json 1.1.0 在
/// `--models` 传入含中文等非 ASCII 字符的绝对路径（如 `%LOCALAPPDATA%\Programs\浩玥工具箱\...`）
/// 时会在初始化阶段直接崩溃退出（0xC0000409），表现为「OCR 引擎加载失败」。
fn start_args(rec: &str, keys: &str, threads: usize) -> Vec<String> {
    vec![
        "--models=models".to_owned(),
        format!("--det={DET}"),
        format!("--cls={CLS}"),
        format!("--rec={rec}"),
        format!("--keys={keys}"),
        "--ensureAscii=1".to_owned(),
        format!("--numThread={threads}"),
        "--maxSideLen=4096".to_owned(),
        "--doAngle=1".to_owned(),
    ]
}

/// 当前是否已有可用的下载版引擎（供界面提示「已就绪」用）。
pub fn downloaded_available() -> bool {
    engine_files_ok(&downloaded_engine_dir())
}

/// 引擎安装进度（原子计数，供界面轮询显示）。
#[derive(Clone, Default)]
pub struct InstallProgress {
    /// 已下载字节数
    pub bytes: std::sync::Arc<AtomicU64>,
    /// 远端总字节数（未知为 0）
    pub total: std::sync::Arc<AtomicU64>,
    /// 阶段：1 下载 / 2 校验 / 3 解压 / 4 替换安装
    pub stage: std::sync::Arc<AtomicU8>,
    /// 取消请求
    pub cancel: std::sync::Arc<AtomicBool>,
}

impl InstallProgress {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn set_stage(&self, s: u8) {
        self.stage.store(s, Ordering::Relaxed);
    }
}

/// 带进度/取消的在线安装（GitHub → 镜像依次尝试；校验完整性后原子替换）。
pub fn install_engine_tracked(prog: Option<&InstallProgress>) -> Result<(), String> {
    let dir = downloaded_engine_dir();
    if engine_files_ok(&dir) {
        return Ok(());
    }
    if prog.map(|p| p.is_cancelled()).unwrap_or(false) {
        return Err("已取消安装".to_owned());
    }
    let root = engine_root();
    std::fs::create_dir_all(&root).map_err(|e| format!("创建引擎目录失败：{e}"))?;
    let exe7z =
        crate::assets::seven_zip().ok_or_else(|| "未找到 7z.exe，请重新安装程序".to_owned())?;
    let zip = std::env::temp_dir().join(format!("haoyue-ocr-engine-{}.zip", std::process::id()));
    let result = download_engine(&zip, prog).and_then(|_| install_from_zip(&zip, &exe7z, prog));
    let _ = std::fs::remove_file(&zip);
    result
}

/// 从本地 zip 安装 OCR 引擎（校验压缩包完整性后解压并原子替换）。
pub fn install_engine_from_zip(
    zip: &std::path::Path,
    prog: Option<&InstallProgress>,
) -> Result<(), String> {
    let dir = downloaded_engine_dir();
    if engine_files_ok(&dir) {
        return Ok(());
    }
    if prog.map(|p| p.is_cancelled()).unwrap_or(false) {
        return Err("已取消安装".to_owned());
    }
    let root = engine_root();
    std::fs::create_dir_all(&root).map_err(|e| format!("创建引擎目录失败：{e}"))?;
    let exe7z =
        crate::assets::seven_zip().ok_or_else(|| "未找到 7z.exe，请重新安装程序".to_owned())?;
    install_from_zip(zip, &exe7z, prog)
}

fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// 用 curl.exe 读取远端文件大小（HEAD 重定向跟随；失败返回 None）。
fn remote_size(url: &str) -> Option<u64> {
    let mut cmd = Command::new("curl.exe");
    cmd.args(["-sIL", "--connect-timeout", "10", "--max-time", "20", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let out = no_window(&mut cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut size = None;
    for line in text.lines() {
        let low = line.trim().to_ascii_lowercase();
        if let Some(v) = low.strip_prefix("content-length:") {
            if let Ok(n) = v.trim().parse::<u64>() {
                size = Some(n);
            }
        }
    }
    size
}

fn timestamp_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 依次尝试 GitHub 与镜像下载引擎压缩包，实时更新进度并支持取消。
fn download_engine(zip: &Path, prog: Option<&InstallProgress>) -> Result<(), String> {
    if let Some(p) = prog {
        p.set_stage(1);
        p.bytes.store(0, Ordering::Relaxed);
        p.total.store(0, Ordering::Relaxed);
    }
    let mut last_err = String::new();
    for url in engine_urls() {
        if prog.map(|p| p.is_cancelled()).unwrap_or(false) {
            return Err("已取消安装".to_owned());
        }
        let _ = std::fs::remove_file(zip);
        if let Some(p) = prog {
            p.bytes.store(0, Ordering::Relaxed);
            p.total
                .store(remote_size(&url).unwrap_or(0), Ordering::Relaxed);
        }
        let mut cmd = Command::new("curl.exe");
        cmd.args([
            "-fL",
            "--connect-timeout",
            "20",
            "--max-time",
            "900",
            "--retry",
            "2",
            "-o",
        ])
        .arg(zip)
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        let mut child = match no_window(&mut cmd).spawn() {
            Ok(c) => c,
            Err(e) => {
                last_err = format!("无法启动 curl.exe：{e}");
                continue;
            }
        };
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => {
                    if let Some(p) = prog {
                        let got = std::fs::metadata(zip).map(|m| m.len()).unwrap_or(0);
                        p.bytes.store(got, Ordering::Relaxed);
                        if p.is_cancelled() {
                            let _ = child.kill();
                            let _ = child.wait();
                            let _ = std::fs::remove_file(zip);
                            return Err("已取消安装".to_owned());
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(120));
                }
                Err(_) => break None,
            }
        };
        let size_ok = std::fs::metadata(zip)
            .map(|m| m.len() > 100_000)
            .unwrap_or(false);
        match status {
            Some(st) if st.success() && size_ok => {
                if let Some(p) = prog {
                    let got = std::fs::metadata(zip).map(|m| m.len()).unwrap_or(0);
                    p.bytes.store(got, Ordering::Relaxed);
                    if p.total.load(Ordering::Relaxed) == 0 {
                        p.total.store(got, Ordering::Relaxed);
                    }
                }
                return Ok(());
            }
            Some(st) => last_err = format!("{url}（退出码 {}）", st.code().unwrap_or(-1)),
            None => last_err = format!("{url}（进程状态异常）"),
        }
    }
    Err(format!("下载 OCR 引擎失败：{last_err}"))
}

/// 从 certutil 输出中提取 SHA256（64 位十六进制）。
fn parse_certutil_hash(out: &str) -> Option<String> {
    for line in out.lines() {
        let hex: String = line.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        if hex.len() == 64 {
            return Some(hex.to_ascii_lowercase());
        }
    }
    None
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let output = Command::new("certutil.exe")
        .args(["-hashfile"])
        .arg(path)
        .arg("SHA256")
        .output()
        .map_err(|e| format!("无法计算 SHA256：{e}"))?;
    if !output.status.success() {
        return Err("无法计算 SHA256（certutil 执行失败）".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_certutil_hash(&text).ok_or_else(|| "无法解析 SHA256 结果".to_owned())
}

/// 可选 SHA256 校验：期望值来自环境变量 `HAOYUE_OCR_ENGINE_SHA256` 或 zip 同名的 `.sha256` 文件。
fn verify_optional_sha256(zip: &Path) -> Result<(), String> {
    let valid = |s: &str| {
        let s = s.trim().to_ascii_lowercase();
        s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
    };
    let env_hash = std::env::var("HAOYUE_OCR_ENGINE_SHA256")
        .ok()
        .filter(|s| valid(s));
    let sidecar = zip.with_extension("zip.sha256");
    let sidecar_hash = std::fs::read_to_string(&sidecar).ok().and_then(|t| {
        t.split_whitespace()
            .next()
            .filter(|s| valid(s))
            .map(|s| s.to_ascii_lowercase())
    });
    let expected = env_hash
        .map(|s| s.trim().to_ascii_lowercase())
        .or(sidecar_hash);
    let actual = sha256_file(zip)?;
    match expected {
        Some(exp) if exp != actual => Err(format!(
            "OCR 引擎压缩包校验和不匹配（期望 {exp}，实际 {actual}）"
        )),
        Some(_) => {
            crate::diag::log("ocr", "OCR 引擎压缩包 SHA256 校验通过");
            Ok(())
        }
        None => {
            crate::diag::log(
                "ocr",
                &format!("OCR 引擎压缩包 SHA256 = {actual}（未配置期望值，跳过比对）"),
            );
            Ok(())
        }
    }
}

fn install_from_zip(
    zip: &Path,
    exe7z: &Path,
    prog: Option<&InstallProgress>,
) -> Result<(), String> {
    if !zip.is_file() {
        return Err("OCR 引擎压缩包不存在".to_owned());
    }
    if let Some(p) = prog {
        p.set_stage(2);
    }
    // 1) 压缩包完整性测试（7z t）
    let mut test = Command::new(exe7z);
    test.arg("t")
        .args(["-y", "-bb0"])
        .arg(zip)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = no_window(&mut test)
        .output()
        .map_err(|e| format!("无法校验 OCR 引擎压缩包：{e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("OCR 引擎压缩包已损坏：{err}"));
    }
    // 2) 可选 SHA256 校验
    verify_optional_sha256(zip)?;
    if prog.map(|p| p.is_cancelled()).unwrap_or(false) {
        return Err("已取消安装".to_owned());
    }
    if let Some(p) = prog {
        p.set_stage(3);
    }
    // 3) 解压到临时目录
    let root = engine_root();
    let tmp = root.join(format!(
        ".install-{}-{}",
        std::process::id(),
        timestamp_millis()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let mut x = Command::new(exe7z);
    x.args(["x", "-y", "-bb0", &format!("-o{}", tmp.display())])
        .arg(zip)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let cleanup = |tmp: &Path| {
        let _ = std::fs::remove_dir_all(tmp);
    };
    let out = match no_window(&mut x).output() {
        Ok(o) => o,
        Err(e) => {
            cleanup(&tmp);
            return Err(format!("解压 OCR 引擎失败：{e}"));
        }
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        cleanup(&tmp);
        return Err(format!("解压 OCR 引擎失败：{err}"));
    }
    let new_dir = tmp.join("umi-ocr");
    if !engine_files_ok(&new_dir) {
        cleanup(&tmp);
        return Err("OCR 引擎文件不完整（缺少模型文件）".to_owned());
    }
    if let Some(p) = prog {
        p.set_stage(4);
    }
    // 4) 原子替换旧引擎目录（失败时恢复备份）
    let target = downloaded_engine_dir();
    let backup = root.join(format!(".umi-ocr.old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&backup);
    if target.exists() {
        if let Err(e) = std::fs::rename(&target, &backup) {
            cleanup(&tmp);
            return Err(format!("替换旧 OCR 引擎失败：{e}"));
        }
    }
    if let Err(e) = std::fs::rename(&new_dir, &target) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, &target);
        }
        cleanup(&tmp);
        return Err(format!("安装 OCR 引擎失败：{e}"));
    }
    let _ = std::fs::remove_dir_all(&backup);
    cleanup(&tmp);
    let marker = serde_json::json!({
        "version": ENGINE_VERSION,
        "asset": ENGINE_ASSET,
        "tag": ENGINE_RELEASE_TAG,
    });
    let _ = std::fs::write(root.join("engine.json"), marker.to_string());
    Ok(())
}

fn engine_dir() -> Option<PathBuf> {
    // 1. 按需下载到用户数据目录的引擎
    let user = downloaded_engine_dir();
    if user.join("RapidOCR-json.exe").is_file() {
        return Some(user);
    }
    // 2. 随包 / 开发树里的 umi-ocr
    let exe = crate::assets::rapid_ocr()?;
    exe.parent().map(|p| p.to_path_buf())
}

/// OCR 引擎是否已安装（按需下载分发）。
pub fn available() -> bool {
    engine_dir()
        .map(|d| d.join("models").join(DET).is_file())
        .unwrap_or(false)
}

impl Ocr {
    /// 启动引擎并等待模型加载完成（冷启动可能需要数十秒）。
    pub fn start(lang: &str) -> Result<Self, String> {
        let Some(dir) = engine_dir() else {
            return Err(
                "OCR 引擎尚未安装（RapidOCR-json.exe，约 40 MB）。请把 Umi-OCR 的 umi-ocr 目录放到程序资源的 bin/ 下。"
                    .to_owned(),
            );
        };
        let exe = dir.join("RapidOCR-json.exe");
        let models = dir.join("models");
        let (rec, keys) = if lang == "en" {
            ("rec_en_PP-OCRv3_infer.onnx", "dict_en.txt")
        } else {
            ("rec_ch_PP-OCRv4_infer.onnx", "dict_chinese.txt")
        };
        // 启动前先确认本语言所需模型文件齐全，缺文件时给出明确原因（而非笼统的加载失败）。
        for f in [DET, CLS, rec, keys, "configs.txt"] {
            if !models.join(f).is_file() {
                return Err(format!(
                    "OCR 引擎缺少模型文件 models/{f}（可能被安全软件隔离或安装不完整，请重新安装 OCR 引擎）"
                ));
            }
        }
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(4);
        let mut cmd = Command::new(&exe);
        cmd.current_dir(&dir)
            .args(start_args(rec, keys, threads))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("启动 OCR 引擎失败：{e}"))?;
        let stdin = child.stdin.take().ok_or("OCR 引擎管道建立失败")?;
        let stdout = child.stdout.take().ok_or("OCR 引擎管道建立失败")?;
        let mut stderr = child.stderr.take();
        let mut reader = BufReader::new(stdout);
        // 握手：等 "OCR init completed."
        let mut ready = false;
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..8 {
            let mut line = String::new();
            if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                break;
            }
            let t = line.trim().to_owned();
            if !t.is_empty() {
                seen.push(t.clone());
            }
            if t.contains("init completed") || t.contains("加载完成") {
                ready = true;
                break;
            }
        }
        if !ready {
            let status = child.try_wait().ok().flatten();
            let _ = child.kill();
            let _ = child.wait();
            let err_tail = stderr
                .as_mut()
                .map(|e| {
                    use std::io::Read;
                    let mut s = String::new();
                    let _ = e.read_to_string(&mut s);
                    s
                })
                .unwrap_or_default();
            crate::diag::log(
                "ocr",
                &format!(
                    "OCR 引擎握手失败：目录={} 退出状态={:?} 输出={:?} stderr={:?}",
                    dir.display(),
                    status,
                    seen,
                    err_tail.trim()
                ),
            );
            let code = status.and_then(|s| s.code()).unwrap_or(-1);
            return Err(if code == 0xC0000409_u32 as i32 {
                "OCR 引擎加载失败（引擎进程异常退出，可能被安全软件拦截；详情见诊断日志）"
                    .to_owned()
            } else if code > 0 {
                format!("OCR 引擎加载失败（退出码 {code}，可能缺少模型文件或被安全软件隔离；详情见诊断日志）")
            } else {
                "OCR 引擎加载失败（缺少模型文件或被安全软件隔离；详情见诊断日志）".to_owned()
            });
        }
        Ok(Self {
            child,
            stdin,
            stdout: reader,
        })
    }

    /// 识别一张图片（PNG 字节）。
    pub fn recognize(&mut self, png: &[u8]) -> Result<Vec<OcrLine>, String> {
        let payload = format!("{{\"image_base64\":\"{}\"}}\n", base64(png));
        self.stdin
            .write_all(payload.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("写入 OCR 引擎失败：{e}"))?;
        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .map_err(|e| format!("读取 OCR 结果失败：{e}"))?;
        if line.trim().is_empty() {
            return Err("OCR 引擎无响应".to_owned());
        }
        let json: serde_json::Value =
            serde_json::from_str(line.trim()).map_err(|e| format!("OCR 结果解析失败：{e}"))?;
        let code = json.get("code").and_then(|v| v.as_i64()).unwrap_or(-1);
        if code == 101 {
            return Ok(Vec::new());
        }
        if code != 100 {
            let msg = json
                .get("data")
                .and_then(|v| v.as_str())
                .unwrap_or("识别失败");
            return Err(format!("OCR 失败：{msg}"));
        }
        let mut out = Vec::new();
        if let Some(items) = json.get("data").and_then(|v| v.as_array()) {
            for item in items {
                let text = item
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned();
                if text.is_empty() {
                    continue;
                }
                let score = item.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, 0, 0);
                if let Some(bx) = item.get("box").and_then(|v| v.as_array()) {
                    for p in bx {
                        if let Some(pair) = p.as_array() {
                            if pair.len() >= 2 {
                                let x = pair[0].as_f64().unwrap_or(0.0) as i32;
                                let y = pair[1].as_f64().unwrap_or(0.0) as i32;
                                x0 = x0.min(x);
                                y0 = y0.min(y);
                                x1 = x1.max(x);
                                y1 = y1.max(y);
                            }
                        }
                    }
                }
                if x0 == i32::MAX {
                    x0 = 0;
                    y0 = 0;
                }
                out.push(OcrLine {
                    text,
                    score,
                    x: x0,
                    y: y0,
                    w: (x1 - x0).max(0),
                    h: (y1 - y0).max(0),
                });
            }
        }
        Ok(out)
    }
}

impl Drop for Ocr {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 版面还原：把行级识别结果整理成可读文本。
///
/// - `smart=false`：按识别顺序逐行输出（纯文本）；
/// - `smart=true`：按纵坐标聚成行、按横坐标排序，行内多段按间隙拼空格/制表符，
///   多行含多段时按表格列用制表符分隔（导出 Excel 时自动分列），段落间空行。
pub fn format_result(lines: &[OcrLine], smart: bool) -> String {
    let mut items: Vec<&OcrLine> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    if items.is_empty() {
        return String::new();
    }
    if !smart {
        return items
            .iter()
            .map(|l| l.text.trim())
            .collect::<Vec<_>>()
            .join("\n");
    }
    items.sort_by_key(|l| (l.y, l.x));
    let mut rows: Vec<Vec<&OcrLine>> = Vec::new();
    for l in items {
        let lc = l.y + l.h / 2;
        if let Some(last) = rows.last_mut() {
            let first = last[0];
            let fc = first.y + first.h / 2;
            let tol = first.h.max(l.h).max(8) / 2 + 4;
            if (lc - fc).abs() <= tol {
                last.push(l);
                continue;
            }
        }
        rows.push(vec![l]);
    }
    for r in &mut rows {
        r.sort_by_key(|l| l.x);
    }
    // 至少两行含 2 个以上子块 → 视为表格/多列，用制表符分列
    let multi_col = rows.iter().filter(|r| r.len() >= 2).count() >= 2;
    let mut out = String::new();
    let mut prev_bottom: Option<i32> = None;
    let mut prev_h = 12i32;
    for r in rows {
        let row_top = r.iter().map(|l| l.y).min().unwrap_or(0);
        let row_bottom = r.iter().map(|l| l.y + l.h).max().unwrap_or(row_top);
        let row_h = r.iter().map(|l| l.h).max().unwrap_or(12);
        if let Some(pb) = prev_bottom {
            let gap = row_top - pb;
            if gap > (prev_h as f32 * 1.2) as i32 && gap > 4 {
                out.push('\n');
            }
        }
        prev_bottom = Some(row_bottom);
        prev_h = row_h;
        let text = if multi_col && r.len() > 1 {
            r.iter()
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join("\t")
        } else {
            let mut s = String::new();
            let mut last_right: Option<i32> = None;
            for l in &r {
                if !s.is_empty() {
                    let gap = l.x - last_right.unwrap_or(l.x);
                    if gap > (row_h / 2).max(6) {
                        s.push('\t');
                    } else {
                        s.push(' ');
                    }
                }
                s.push_str(l.text.trim());
                last_right = Some(l.x + l.w);
            }
            s
        };
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&text);
    }
    out
}

/// 标准 base64 编码（避免额外依赖）。
pub fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64编码符合标准() {
        assert_eq!(base64(b"hello"), "aGVsbG8=");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
        assert_eq!(base64(b""), "");
    }

    #[test]
    fn 版面还原按行聚合与分列() {
        let mk = |text: &str, x: i32, y: i32, w: i32, h: i32| OcrLine {
            text: text.to_owned(),
            score: 1.0,
            x,
            y,
            w,
            h,
        };
        let lines = vec![
            mk("姓名", 10, 10, 40, 20),
            mk("张三", 200, 11, 40, 20),
            mk("性别", 10, 40, 40, 20),
            mk("男", 200, 40, 20, 20),
        ];
        let smart = format_result(&lines, true);
        assert!(smart.contains("姓名\t张三"), "表格应分列：{smart}");
        assert!(smart.contains("性别\t男"), "表格应分列：{smart}");
        let plain = format_result(&lines, false);
        assert!(plain.lines().count() == 4);
    }

    #[test]
    fn certutil输出解析出sha256() {
        let hash = "ab".repeat(32);
        let out = format!("SHA256 的 x.zip 哈希:\n{hash}\nCertUtil: -hashfile 命令成功完成。\n");
        assert_eq!(parse_certutil_hash(&out).as_deref(), Some(hash.as_str()));
        assert!(parse_certutil_hash("SHA1 的 x.exe 哈希:\n0123\n完成").is_none());
    }

    #[test]
    fn 引擎参数使用相对模型路径() {
        let args = start_args("rec_ch_PP-OCRv4_infer.onnx", "dict_chinese.txt", 4);
        // 模型路径必须是相对路径：绝对路径若含中文（安装目录「浩玥工具箱」）会让引擎启动崩溃
        assert!(args.iter().any(|a| a == "--models=models"), "{args:?}");
        for a in &args {
            assert!(
                !a.contains(":\\") && !a.contains(":/"),
                "不应出现绝对路径：{a}"
            );
        }
        for expect in [
            "--det=ch_PP-OCRv3_det_infer.onnx",
            "--cls=ch_ppocr_mobile_v2.0_cls_infer.onnx",
            "--rec=rec_ch_PP-OCRv4_infer.onnx",
            "--keys=dict_chinese.txt",
            "--numThread=4",
        ] {
            assert!(
                args.iter().any(|a| a == expect),
                "缺少参数 {expect}：{args:?}"
            );
        }
        let en = start_args("rec_en_PP-OCRv3_infer.onnx", "dict_en.txt", 8);
        assert!(en.iter().any(|a| a == "--rec=rec_en_PP-OCRv3_infer.onnx"));
        assert!(en.iter().any(|a| a == "--keys=dict_en.txt"));
    }

    #[test]
    fn 安装进度可取消且阶段可写() {
        let p = InstallProgress::default();
        assert!(!p.is_cancelled());
        p.set_stage(3);
        assert_eq!(p.stage.load(Ordering::Relaxed), 3);
        p.cancel.store(true, Ordering::Relaxed);
        assert!(p.is_cancelled());
    }

    /// 端到端：自绘中文 → 编码 PNG → 引擎识别。
    /// 需要本机已安装 OCR 引擎：`cargo test -p haoyue-app -- --ignored --nocapture`
    #[test]
    #[ignore = "需要本机 OCR 引擎（约 40MB，按需分发）"]
    fn 引擎可识别自绘中文() {
        assert!(available(), "本机未安装 OCR 引擎");
        let mask = crate::text::render_text("浩玥工具箱", 64, true).expect("文本渲染失败");
        let mut img = image::RgbaImage::from_pixel(
            mask.width() + 40,
            mask.height() + 20,
            image::Rgba([255, 255, 255, 255]),
        );
        for (x, y, px) in mask.enumerate_pixels() {
            let a = px[3] as f32 / 255.0;
            let v = (255.0 * (1.0 - a)).round() as u8;
            img.put_pixel(x + 20, y + 10, image::Rgba([v, v, v, 255]));
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let mut engine = Ocr::start("ch").expect("引擎启动失败");
        let lines = engine.recognize(&buf.into_inner()).expect("识别失败");
        let text: String = lines.iter().map(|l| l.text.as_str()).collect();
        println!("识别结果：{text:?}");
        assert!(
            text.contains("浩玥") || text.contains("工具箱"),
            "识别结果异常：{text}"
        );
    }
}
