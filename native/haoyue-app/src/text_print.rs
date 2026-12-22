//! 纯文本打印：按 A4 300DPI 排版成多页位图，再交给 GDI 静默打印。
//!
//! 文本排版走 GDI 真实字体度量（微软雅黑），自动折行、分页；
//! 打印链路与图片一致，因此同样支持份数与单双面。

use image::RgbaImage;

/// A4 尺寸（300DPI）。
const PAGE_W: u32 = 2480;
const PAGE_H: u32 = 3508;
/// 页边距 10mm。
const MARGIN: u32 = 118;
/// 正文字号 11pt。
const FONT_PX: u32 = 46;
/// 行距倍数。
const LINE_GAP: f32 = 1.65;

/// 读取文本文件：优先 UTF-8（含 BOM），否则按 GBK 解码（中文 Windows 常见）。
pub fn read_text_file(path: &std::path::Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取失败：{e}"))?;
    if let Ok(text) = std::str::from_utf8(&bytes) {
        return Ok(text.trim_start_matches('\u{feff}').to_owned());
    }
    Ok(decode_gbk(&bytes))
}

/// 用系统代码页（936）解码 GBK 字节。
#[cfg(windows)]
pub(crate) fn decode_gbk(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_ACP, MB_ERR_INVALID_CHARS};
    unsafe {
        let len = MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        );
        if len <= 0 {
            return String::from_utf8_lossy(bytes).to_string();
        }
        let mut buf = vec![0u16; len as usize];
        let got = MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            bytes.len() as i32,
            buf.as_mut_ptr(),
            len,
        );
        if got <= 0 {
            return String::from_utf8_lossy(bytes).to_string();
        }
        String::from_utf16_lossy(&buf[..got as usize])
    }
}

#[cfg(not(windows))]
pub(crate) fn decode_gbk(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// 把纯文本排版成若干页 A4 位图。
pub fn layout_text_pages(text: &str) -> Vec<RgbaImage> {
    let line_h = (FONT_PX as f32 * LINE_GAP) as u32;
    let max_w = PAGE_W - MARGIN * 2;
    let per_page = ((PAGE_H - MARGIN * 2) / line_h).max(1) as usize;

    let mut lines: Vec<String> = Vec::new();
    for raw in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let line = raw.replace('\t', "    ");
        if line.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        if crate::text::measure_text(&line, FONT_PX) <= max_w {
            lines.push(line);
            continue;
        }
        // 超宽行逐字折行
        let mut cur = String::new();
        for ch in line.chars() {
            let mut probe = cur.clone();
            probe.push(ch);
            if crate::text::measure_text(&probe, FONT_PX) > max_w && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur.push(ch);
            } else {
                cur = probe;
            }
        }
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }

    let mut pages = Vec::new();
    for chunk in lines.chunks(per_page) {
        let mut page = RgbaImage::from_pixel(PAGE_W, PAGE_H, image::Rgba([255, 255, 255, 255]));
        for (i, line) in chunk.iter().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let Some(glyphs) = crate::text::render_text(line, FONT_PX, false) else {
                continue;
            };
            let ink = crate::text::tint(&glyphs, [28, 28, 28], 1.0);
            let y = MARGIN + (i as u32) * line_h;
            image::imageops::overlay(&mut page, &ink, MARGIN as i64, y as i64);
        }
        pages.push(page);
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 空文本也有一页() {
        let pages = layout_text_pages("");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].dimensions(), (PAGE_W, PAGE_H));
    }

    #[test]
    fn 长文本自动分页() {
        let text = "第一行\n".repeat(200);
        let pages = layout_text_pages(&text);
        assert!(pages.len() >= 2, "200 行应分成多页，实际 {}", pages.len());
    }

    #[test]
    fn 文本页真的画上了字() {
        let pages = layout_text_pages("浩玥工具箱 ABC 123");
        let page = &pages[0];
        let dark = page.pixels().filter(|p| p[0] < 128).count();
        assert!(dark > 200, "页面上应有文字像素，实际深色像素 {dark}");
    }

    #[test]
    fn 读取utf8文本() {
        let path = std::env::temp_dir().join("haoyue-text-utf8.txt");
        std::fs::write(&path, "浩玥工具箱\n第二行").unwrap();
        let text = read_text_file(&path).unwrap();
        assert!(text.contains("浩玥工具箱"));
        let _ = std::fs::remove_file(&path);
    }
}
