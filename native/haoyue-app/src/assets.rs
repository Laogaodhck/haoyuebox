//! 随包资源定位：模型、7-Zip、RapidOCR 等外部文件。
//!
//! 运行期查找顺序：可执行文件同级 → 上级 → 安装资源目录 → 用户数据目录，
//! 最后回退到开发树（`native/assets` 与 `native/bin`），便于 `cargo run` 直接调试。

use std::path::PathBuf;

/// 可执行文件所在目录。
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn candidates(rel: &str) -> Vec<PathBuf> {
    let exe = exe_dir();
    let mut out = vec![
        exe.join(rel),
        exe.join("resources").join(rel),
        exe.join("..").join(rel),
        exe.join("..").join("..").join(rel),
    ];
    out.push(crate::state::data_dir().join(rel));
    // 开发树：native/haoyue-app/src -> native/assets 与 native/bin
    let native_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    out.push(native_root.join("assets").join(rel));
    out.push(native_root.join("bin").join(rel));
    out
}

/// 按相对路径定位资源文件。
pub fn resource(rel: &str) -> Option<PathBuf> {
    candidates(rel).into_iter().find(|p| p.is_file())
}

/// 人像抠图模型（MODNet ONNX）。
pub fn model(name: &str) -> Option<PathBuf> {
    resource(&format!("models/{name}"))
}

/// 7-Zip 命令行程序（随包分发的 `bin/7z.exe`，同目录附带 `7z.dll`）。
pub fn seven_zip() -> Option<PathBuf> {
    resource("bin/7z.exe")
}

/// RapidOCR 命令行程序（按需下载分发，或手动放到 `bin/umi-ocr/`）。
pub fn rapid_ocr() -> Option<PathBuf> {
    resource("bin/umi-ocr/RapidOCR-json.exe")
}

/// 应用版本号。
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
