//! 毫米 / 像素 / 微米换算。
//!
//! 打印页尺寸在 Windows 侧以「微米」为单位（`DEVMODE`/`PAGESETUPDLG` 同规），
//! 图像尺寸以像素与 DPI 表达，二者在此统一。

/// 每英寸的毫米数（国际英寸定义）。
pub const MM_PER_INCH: f32 = 25.4;

/// 毫米 → 像素（按 DPI 四舍五入）。
pub fn mm_to_px(mm: f32, dpi: u32) -> u32 {
    (mm / MM_PER_INCH * dpi as f32).round().max(0.0) as u32
}

/// 像素 → 毫米（按 DPI）。
pub fn px_to_mm(px: u32, dpi: u32) -> f32 {
    if dpi == 0 {
        return 0.0;
    }
    px as f32 * MM_PER_INCH / dpi as f32
}

/// 毫米 → 微米（打印纸张尺寸）。
pub fn mm_to_microns(mm: f32) -> i32 {
    (mm * 1000.0).round() as i32
}

/// 微米 → 毫米。
pub fn microns_to_mm(um: i32) -> f32 {
    um as f32 / 1000.0
}

/// 常见命名纸张的竖向毫米尺寸（与 `js/print.js` 的 `PRINT_PAPERS` 对齐）。
pub fn named_paper_mm(name: &str) -> Option<(f32, f32)> {
    match name {
        "A4" => Some((210.0, 297.0)),
        "A5" => Some((148.0, 210.0)),
        "A3" => Some((297.0, 420.0)),
        "B5" => Some((176.0, 250.0)),
        "Letter" => Some((215.9, 279.4)),
        "6inch" | "6寸" => Some((102.0, 152.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 六寸相纸尺寸() {
        assert_eq!(named_paper_mm("6inch"), Some((102.0, 152.0)));
        assert_eq!(named_paper_mm("A4"), Some((210.0, 297.0)));
        assert_eq!(named_paper_mm("?"), None);
    }

    #[test]
    fn 毫米像素往返() {
        let px = mm_to_px(25.0, 300);
        assert_eq!(px, 295);
        assert!((px_to_mm(295, 300) - 25.0).abs() < 0.05);
    }

    #[test]
    fn 微米换算() {
        assert_eq!(mm_to_microns(102.0), 102_000);
        assert!((microns_to_mm(152_000) - 152.0).abs() < 1e-6);
    }
}
