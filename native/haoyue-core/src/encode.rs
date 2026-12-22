//! 图片编码与保存（JPG / PNG / WebP 输入，JPG / PNG 输出）。
//!
//! 输出后按 [`crate::dpi`] 注入物理分辨率，保证打印尺寸正确。

use std::io::Cursor;
use std::path::Path;

use image::{ImageEncoder, RgbaImage};

use crate::dpi;

/// 输出格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    WebP,
}

impl Format {
    /// 按扩展名识别，未知回退 PNG。
    pub fn from_ext(ext: &str) -> Format {
        match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "jfif" => Format::Jpeg,
            "webp" => Format::WebP,
            _ => Format::Png,
        }
    }

    pub fn from_key(key: &str) -> Format {
        match key {
            "jpg" | "jpeg" => Format::Jpeg,
            "webp" => Format::WebP,
            _ => Format::Png,
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::WebP => "webp",
        }
    }
}

/// 编码为字节流；JPEG 会先按 `bg` 拍平透明通道。
pub fn encode(
    img: &RgbaImage,
    format: Format,
    quality: u8,
    dpi_value: u32,
    bg: [u8; 3],
) -> Result<Vec<u8>, String> {
    match format {
        Format::Png => {
            let mut buf = Cursor::new(Vec::new());
            img.write_to(&mut buf, image::ImageFormat::Png)
                .map_err(|e| format!("PNG 编码失败：{e}"))?;
            Ok(dpi::set_png_dpi(&buf.into_inner(), dpi_value))
        }
        Format::Jpeg => {
            let mut flat = RgbaImage::from_pixel(
                img.width(),
                img.height(),
                image::Rgba([bg[0], bg[1], bg[2], 255]),
            );
            for (dst, src) in flat.pixels_mut().zip(img.pixels()) {
                let a = src[3] as f32 / 255.0;
                for c in 0..3 {
                    dst[c] = (src[c] as f32 * a + bg[c] as f32 * (1.0 - a))
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
            let rgb = image::DynamicImage::ImageRgba8(flat).to_rgb8();
            let mut buf = Vec::new();
            let encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| format!("JPEG 编码失败：{e}"))?;
            Ok(dpi::set_jpeg_dpi(&buf, dpi_value))
        }
        Format::WebP => {
            let mut buf = Vec::new();
            let encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut buf);
            encoder
                .write_image(
                    img.as_raw(),
                    img.width(),
                    img.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| format!("WebP 编码失败：{e}"))?;
            Ok(buf)
        }
    }
}

/// 编码并写入文件；父目录不存在时自动创建。
pub fn save(
    path: &Path,
    img: &RgbaImage,
    format: Format,
    quality: u8,
    dpi_value: u32,
    bg: [u8; 3],
) -> Result<(), String> {
    let bytes = encode(img, format, quality, dpi_value, bg)?;
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败：{e}"))?;
        }
    }
    std::fs::write(path, bytes).map_err(|e| format!("写入文件失败：{e}"))
}

/// 读入图片文件（含 EXIF 方向纠正）。
pub fn load(path: &Path) -> Result<RgbaImage, String> {
    let img = image::ImageReader::open(path)
        .map_err(|e| format!("打开图片失败：{e}"))?
        .with_guessed_format()
        .map_err(|e| format!("识别图片格式失败：{e}"))?
        .decode()
        .map_err(|e| format!("解码图片失败：{e}"))?;
    Ok(img.to_rgba8())
}

/// 目标体积压缩结果。
#[derive(Debug, Clone)]
pub struct TargetOut {
    pub bytes: Vec<u8>,
    /// 最终采用的编码质量（PNG / 无损 WebP 恒为 95）
    pub quality: u8,
    pub width: u32,
    pub height: u32,
    /// 是否已压到目标体积以内（目标极端偏小时可能达不到）
    pub fits: bool,
}

/// 把图片压到不超过 `target_bytes` 字节。
///
/// - JPEG：质量在 30–95 间二分，取满足体积的最高质量；仍超标则等比缩小后重试；
/// - PNG / WebP（本实现编码为无损）：只能靠等比缩小逼近。
///
/// 先按 `max_edge`（0 表示不限制）限制最长边，之后必要时每轮缩到 0.85 倍，
/// 长边缩到 64px 为止；达不到目标时返回已得到的最小结果（`fits=false`）。
pub fn encode_to_target(
    img: &RgbaImage,
    format: Format,
    target_bytes: u64,
    dpi_value: u32,
    bg: [u8; 3],
    max_edge: u32,
) -> Result<TargetOut, String> {
    let target = target_bytes.max(1);
    let mut cur = if max_edge > 0 {
        limit_edge(img, max_edge)
    } else {
        img.clone()
    };
    let mut best: Option<TargetOut> = None;
    for _ in 0..=12 {
        if format == Format::Jpeg {
            let mut lo = 30u8;
            let mut hi = 95u8;
            let mut fit: Option<(Vec<u8>, u8)> = None;
            let mut smallest: Option<(Vec<u8>, u8)> = None;
            while lo <= hi {
                let mid = lo + (hi - lo) / 2;
                let bytes = encode(&cur, format, mid, dpi_value, bg)?;
                if bytes.len() as u64 <= target {
                    fit = Some((bytes, mid));
                    lo = mid + 1;
                } else {
                    if smallest
                        .as_ref()
                        .map(|(b, _)| bytes.len() < b.len())
                        .unwrap_or(true)
                    {
                        smallest = Some((bytes, mid));
                    }
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                }
            }
            if let Some((bytes, quality)) = fit {
                return Ok(TargetOut {
                    bytes,
                    quality,
                    width: cur.width(),
                    height: cur.height(),
                    fits: true,
                });
            }
            let (bytes, quality) = match smallest {
                Some(v) => v,
                None => (encode(&cur, format, 30, dpi_value, bg)?, 30),
            };
            let out = TargetOut {
                bytes,
                quality,
                width: cur.width(),
                height: cur.height(),
                fits: false,
            };
            if best
                .as_ref()
                .map(|b| out.bytes.len() < b.bytes.len())
                .unwrap_or(true)
            {
                best = Some(out);
            }
        } else {
            let bytes = encode(&cur, format, 95, dpi_value, bg)?;
            let fits = bytes.len() as u64 <= target;
            let out = TargetOut {
                bytes,
                quality: 95,
                width: cur.width(),
                height: cur.height(),
                fits,
            };
            if fits {
                return Ok(out);
            }
            if best
                .as_ref()
                .map(|b| out.bytes.len() < b.bytes.len())
                .unwrap_or(true)
            {
                best = Some(out);
            }
        }
        let (w, h) = (cur.width(), cur.height());
        if w.max(h) <= 64 {
            break;
        }
        let nw = ((w as f32 * 0.85).round() as u32).clamp(1, w.saturating_sub(1).max(1));
        let nh = ((h as f32 * 0.85).round() as u32).clamp(1, h.saturating_sub(1).max(1));
        cur = image::imageops::resize(&cur, nw, nh, image::imageops::FilterType::CatmullRom);
    }
    best.ok_or_else(|| "无法压缩到目标体积".to_owned())
}

/// 缩放限边（保持比例，长边不超过 `max_edge`）。
pub fn limit_edge(img: &RgbaImage, max_edge: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= max_edge {
        return img.clone();
    }
    let k = max_edge as f32 / w.max(h) as f32;
    let nw = ((w as f32 * k).round() as u32).max(1);
    let nh = ((h as f32 * k).round() as u32).max(1);
    image::imageops::resize(img, nw, nh, image::imageops::FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> RgbaImage {
        let mut img = RgbaImage::new(16, 12);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([(x * 10) as u8, (y * 10) as u8, 120, 255]);
        }
        img
    }

    #[test]
    fn png编码带dpi且可回读() {
        let bytes = encode(&sample(), Format::Png, 92, 300, [255, 255, 255]).unwrap();
        assert_eq!(dpi::png_dpi(&bytes), Some(300));
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (16, 12));
    }

    #[test]
    fn jpeg编码带dpi且可回读() {
        let bytes = encode(&sample(), Format::Jpeg, 90, 300, [255, 255, 255]).unwrap();
        assert_eq!(dpi::jpeg_dpi(&bytes), Some(300));
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (16, 12));
    }

    #[test]
    fn jpeg拍平透明通道为底色() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 0]));
        let bytes = encode(&img, Format::Jpeg, 95, 300, [255, 255, 255]).unwrap();
        let back = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let p = back.get_pixel(1, 1);
        assert!(p[0] > 240 && p[1] > 240 && p[2] > 240);
    }

    #[test]
    fn 限边缩放() {
        let img = RgbaImage::new(3200, 1600);
        let out = limit_edge(&img, 1600);
        assert_eq!(out.dimensions(), (1600, 800));
        let same = limit_edge(&RgbaImage::new(100, 100), 1600);
        assert_eq!(same.dimensions(), (100, 100));
    }

    #[test]
    fn 扩展名映射() {
        assert_eq!(Format::from_ext("JPG"), Format::Jpeg);
        assert_eq!(Format::from_ext("png"), Format::Png);
        assert_eq!(Format::from_ext("webp"), Format::WebP);
        assert_eq!(Format::from_ext("bmp"), Format::Png);
    }

    #[test]
    fn webp无损编码可回读() {
        let bytes = encode(&sample(), Format::WebP, 100, 300, [255, 255, 255]).unwrap();
        assert!(bytes.starts_with(b"RIFF"));
        let back = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (16, 12));
        assert_eq!(back.get_pixel(3, 4).0, sample().get_pixel(3, 4).0);
    }

    /// 高频噪声图：体积对质量敏感，适合验证目标体积压缩。
    fn noisy(w: u32, h: u32) -> RgbaImage {
        image::RgbaImage::from_fn(w, h, |x, y| {
            let v = ((x * 37 + y * 91 + (x * y) % 251) % 256) as u8;
            image::Rgba([v, v.wrapping_mul(3), 255 - v, 255])
        })
    }

    #[test]
    fn 目标体积jpeg二分达标且保持尺寸() {
        let img = noisy(320, 240);
        let base = encode(&img, Format::Jpeg, 90, 300, [255, 255, 255]).unwrap();
        let target = (base.len() as u64 * 55 / 100).max(2_000);
        let out = encode_to_target(&img, Format::Jpeg, target, 300, [255, 255, 255], 0).unwrap();
        assert!(out.fits, "应能达到目标体积");
        assert!(
            out.bytes.len() as u64 <= target,
            "{} > {target}",
            out.bytes.len()
        );
        assert!(
            out.quality < 90 && out.quality >= 30,
            "质量 {}",
            out.quality
        );
        assert_eq!((out.width, out.height), (320, 240));
        let back = image::load_from_memory(&out.bytes).unwrap();
        assert_eq!((back.width(), back.height()), (320, 240));
    }

    #[test]
    fn 目标体积过小时自动等比缩小() {
        let img = noisy(512, 384);
        let out = encode_to_target(&img, Format::Jpeg, 12_000, 300, [255, 255, 255], 0).unwrap();
        assert!(out.fits, "缩小后应达标");
        assert!(out.bytes.len() <= 12_000);
        assert!(out.width < 512 && out.height < 384, "应缩小尺寸");
        let ratio = out.width as f32 / out.height as f32;
        assert!((ratio - 4.0 / 3.0).abs() < 0.02, "保持宽高比 {ratio}");
    }

    #[test]
    fn 目标体积极端偏小时返回最小结果并标记未达标() {
        let img = noisy(96, 96);
        let out = encode_to_target(&img, Format::Jpeg, 10, 300, [255, 255, 255], 0).unwrap();
        assert!(!out.fits, "10 字节不可达");
        assert!(out.bytes.len() > 10);
        assert!(out.width <= 64 && out.height <= 64, "应缩到下限");
    }

    #[test]
    fn 目标体积支持max_edge预限制() {
        let img = noisy(640, 320);
        let out = encode_to_target(&img, Format::Jpeg, 100_000, 300, [255, 255, 255], 320).unwrap();
        assert!(out.fits);
        assert_eq!((out.width, out.height), (320, 160));
    }
}
