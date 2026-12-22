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
pub fn encode(img: &RgbaImage, format: Format, quality: u8, dpi_value: u32, bg: [u8; 3]) -> Result<Vec<u8>, String> {
    match format {
        Format::Png => {
            let mut buf = Cursor::new(Vec::new());
            img.write_to(&mut buf, image::ImageFormat::Png)
                .map_err(|e| format!("PNG 编码失败：{e}"))?;
            Ok(dpi::set_png_dpi(&buf.into_inner(), dpi_value))
        }
        Format::Jpeg => {
            let mut flat = RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([bg[0], bg[1], bg[2], 255]));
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
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut buf,
                quality.clamp(1, 100),
            );
            encoder
                .write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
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
}
