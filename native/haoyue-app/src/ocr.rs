//! OCR：调用 RapidOCR-json 子进程（PaddleOCR-json 管道协议）。
//!
//! 启动后 stdout 输出 `OCR init completed.` 表示模型就绪；识别时向 stdin
//! 写一行 `{"image_base64":"…"}`，再读一行 JSON：
//! `{code, data:[{text, score, box}]}`，`code=100` 成功、`101` 无文字。

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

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

/// 按需下载的引擎精简包版本（与 Electron 版共用同一 Release 资产）。
pub const ENGINE_VERSION: &str = "2.1.5";
const ENGINE_ASSET: &str = "haoyue-ocr-engine-2.1.5.zip";
const ENGINE_RELEASE_TAG: &str = "ocr-engine-2.1.5";
const DEFAULT_ENGINE_URL: &str = "https://github.com/Laogaodhck/haoyuebox/releases/download/ocr-engine-2.1.5/haoyue-ocr-engine-2.1.5.zip";
/// GitHub 直连不可达时的镜像回退（只加前缀，不改包内容）。
const ENGINE_MIRRORS: &[&str] = &["https://gh-proxy.com/", "https://ghproxy.net/"];
/// 精简包必须包含的文件（与 Electron 版 ocr-engine.js 对齐）。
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

/// 当前是否已有可用的下载版引擎（供界面提示「已就绪」用）。
pub fn downloaded_available() -> bool {
    engine_files_ok(&downloaded_engine_dir())
}

/// 下载并安装 OCR 引擎到用户数据目录（约 40 MB，离线可用）。
///
/// 用系统自带 curl.exe 下载（按 GitHub → 镜像依次尝试），再用随包 7z 解压。
pub fn install_engine() -> Result<(), String> {
    let root = engine_root();
    let dir = downloaded_engine_dir();
    if engine_files_ok(&dir) {
        return Ok(());
    }
    std::fs::create_dir_all(&root).map_err(|e| format!("创建引擎目录失败：{e}"))?;
    let exe7z =
        crate::assets::seven_zip().ok_or_else(|| "未找到 7z.exe，请重新安装程序".to_owned())?;
    let zip = std::env::temp_dir().join(format!("haoyue-ocr-engine-{}.zip", std::process::id()));
    let mut last_err = String::new();
    let mut ok = false;
    for url in engine_urls() {
        let _ = std::fs::remove_file(&zip);
        let status = Command::new("curl.exe")
            .args(["-sL", "--max-time", "600", "-o"])
            .arg(&zip)
            .arg(&url)
            .stdin(Stdio::null())
            .status();
        match status {
            Ok(st)
                if st.success()
                    && std::fs::metadata(&zip)
                        .map(|m| m.len() > 100_000)
                        .unwrap_or(false) =>
            {
                ok = true;
                break;
            }
            Ok(st) => last_err = format!("{url}（退出码 {}）", st.code().unwrap_or(-1)),
            Err(e) => last_err = format!("无法启动 curl.exe：{e}"),
        }
    }
    if !ok {
        let _ = std::fs::remove_file(&zip);
        return Err(format!("下载 OCR 引擎失败：{last_err}"));
    }
    let mut cmd = Command::new(&exe7z);
    cmd.args(["x", "-y", &format!("-o{}", root.display())])
        .arg(&zip)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("解压 OCR 引擎失败：{e}"))?;
    let _ = std::fs::remove_file(&zip);
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("解压 OCR 引擎失败：{err}"));
    }
    if !engine_files_ok(&dir) {
        return Err("OCR 引擎文件不完整（缺少模型文件）".to_owned());
    }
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
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(4);
        let mut cmd = Command::new(&exe);
        cmd.current_dir(&dir)
            .args([
                format!("--models={}", models.display()),
                format!("--det={DET}"),
                format!("--cls={CLS}"),
                format!("--rec={rec}"),
                format!("--keys={keys}"),
                "--ensureAscii=1".to_owned(),
                format!("--numThread={threads}"),
                "--maxSideLen=4096".to_owned(),
                "--doAngle=1".to_owned(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 OCR 引擎失败：{e}"))?;
        let stdin = child.stdin.take().ok_or("OCR 引擎管道建立失败")?;
        let stdout = child.stdout.take().ok_or("OCR 引擎管道建立失败")?;
        let mut reader = BufReader::new(stdout);
        // 握手：等 "OCR init completed."
        let mut ready = false;
        for _ in 0..8 {
            let mut line = String::new();
            if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                break;
            }
            if line.contains("init completed") || line.contains("加载完成") {
                ready = true;
                break;
            }
        }
        if !ready {
            let _ = child.kill();
            return Err("OCR 引擎加载失败（缺少模型文件或被安全软件隔离）".to_owned());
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
        assert!(text.contains("浩玥") || text.contains("工具箱"), "识别结果异常：{text}");
    }
}
