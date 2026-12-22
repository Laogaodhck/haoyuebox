//! 随包资源定位：模型、7-Zip、RapidOCR 等外部文件。
//!
//! 运行期查找顺序：可执行文件同级 → 上级 → 安装资源目录 → 用户数据目录，
//! 最后回退到开发树（`native/assets`），便于 `cargo run` 直接调试。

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
    // 开发树：native/haoyue-app/src -> native/assets
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join(rel);
    out.push(dev);
    // 仓库根目录（Electron 版资源，如 electron/bin/7z.exe）
    out.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(rel),
    );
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

/// 7-Zip 命令行程序（沿用 Electron 版随包二进制）。
pub fn seven_zip() -> Option<PathBuf> {
    resource("electron/bin/7z.exe").or_else(|| resource("bin/7z.exe"))
}

/// RapidOCR 命令行程序（按需下载分发）。
pub fn rapid_ocr() -> Option<PathBuf> {
    resource("electron/bin/umi-ocr/RapidOCR-json.exe")
        .or_else(|| resource("bin/umi-ocr/RapidOCR-json.exe"))
}

/// 应用版本号。
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
