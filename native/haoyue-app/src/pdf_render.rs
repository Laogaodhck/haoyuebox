//! PDF 渲染：借 Windows 10/11 自带的 `Windows.Data.Pdf` （WinRT）逐页转 PNG。
//!
//! Rust 侧没有可直接调用的 PDF 渲染引擎，直接手写解析器又无法处理字体与
//! 矢量绘制，因此这里通过 PowerShell 调用系统组件（Win10 及以上均自带），
//! 不引入 pdfium/mupdf 等额外二进制，也不影响离线使用。

use std::path::{Path, PathBuf};
use std::process::Command;

use image::RgbaImage;

/// 内嵌的渲染脚本（运行时写到临时目录执行，避免打包遗漏）。
const RENDER_SCRIPT: &str = include_str!("../../assets/scripts/pdf-render.ps1");

/// 把 PDF 指定页渲染成图片（300DPI 下 A4 约 2480×3508）。
///
/// `pages` 为 `(起始页, 结束页)`，从 1 开始；`None` 表示全部页。
pub fn render_pdf(
    path: &Path,
    dpi: u32,
    pages: Option<(u32, u32)>,
) -> Result<Vec<RgbaImage>, String> {
    if !path.is_file() {
        return Err("PDF 文件不存在".to_owned());
    }
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let script = dir.join("pdf-render.ps1");
    std::fs::write(&script, RENDER_SCRIPT).map_err(|e| format!("写出脚本失败：{e}"))?;
    let out_dir = dir.join("pages");
    let (start, end) = pages.unwrap_or((1, 0));

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        &script.display().to_string(),
        "-Src",
        &path.display().to_string(),
        "-OutDir",
        &out_dir.display().to_string(),
        "-Dpi",
        &dpi.clamp(72, 600).to_string(),
        "-Start",
        &start.to_string(),
        "-End",
        &end.to_string(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("无法启动渲染组件：{e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let err = err.trim();
        let msg = if err.is_empty() {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        } else {
            err.lines().last().unwrap_or(err).to_owned()
        };
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!("PDF 渲染失败（需要 Windows 10 及以上）：{msg}"));
    }

    let mut files: Vec<PathBuf> = std::fs::read_dir(&out_dir)
        .map_err(|e| format!("读取渲染结果失败：{e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .map(|e| e.eq_ignore_ascii_case("png"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    let mut images = Vec::new();
    for f in &files {
        if let Ok(img) = haoyue_core::encode::load(f) {
            images.push(img);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    if images.is_empty() {
        return Err("没有渲染出任何页面".to_owned());
    }
    Ok(images)
}

fn temp_dir() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("haoyue-pdf-{}-{stamp}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实渲染：生成一页 PDF 再渲染成图片（依赖系统 Windows.Data.Pdf）。
    #[test]
    fn 渲染一页pdf得到图片() {
        let img = RgbaImage::from_pixel(120, 80, image::Rgba([240, 240, 240, 255]));
        let pdf = crate::pdf::images_to_pdf(&[img], 96.0).unwrap();
        let path = std::env::temp_dir().join("haoyue-render-test.pdf");
        std::fs::write(&path, &pdf).unwrap();
        let pages = render_pdf(&path, 96, None).unwrap();
        assert_eq!(pages.len(), 1, "应渲染出 1 页");
        assert!(pages[0].width() > 40 && pages[0].height() > 20);
        let _ = std::fs::remove_file(&path);
    }
}
