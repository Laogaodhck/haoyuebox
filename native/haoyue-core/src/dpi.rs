//! 导出图片的物理分辨率（DPI）注入（对应 `js/dpi.js`）。
//!
//! - PNG：插入/替换 `pHYs` 块（像素/米），保证输出仅含一个 `pHYs`。
//! - JPEG：修补/插入 JFIF `APP0` 的密度字段（单位：英寸）。
//!
//! 纯字节操作，不重新编码像素，导出速度与画质不受影响。

const PNG_SIGNATURE: [u8; 4] = [0x89, 0x50, 0x4E, 0x47];

fn crc32(bytes: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(bytes);
    hasher.finalize()
}

fn be_u32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// 为 PNG 字节注入 DPI；非 PNG 输入原样返回。
pub fn set_png_dpi(src: &[u8], dpi: u32) -> Vec<u8> {
    if src.len() < 8 || src[..4] != PNG_SIGNATURE {
        return src.to_vec();
    }
    let ppm = (dpi as f32 / 0.0254).round() as u32;

    // 定位 IHDR 结束位置，判断是否已有 pHYs（顺序遍历时跳过旧块）
    let mut pos = 8usize;
    let mut ihdr_end: Option<usize> = None;
    let mut has_phys = false;
    while pos + 8 <= src.len() {
        let len = be_u32(&src[pos..pos + 4]) as usize;
        let ty = &src[pos + 4..pos + 8];
        let end = pos.saturating_add(12).saturating_add(len);
        if end > src.len() {
            break;
        }
        match ty {
            b"IHDR" => ihdr_end = Some(end),
            b"pHYs" => has_phys = true,
            b"IEND" => break,
            _ => {}
        }
        pos = end;
    }
    let Some(ihdr_end) = ihdr_end else {
        return src.to_vec();
    };

    // 构造新 pHYs 块：长度 9 + 类型 + 数据 + CRC
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&ppm.to_be_bytes());
    chunk.extend_from_slice(&ppm.to_be_bytes());
    chunk.push(1); // 单位：米
    let crc = crc32(&chunk[4..17]);
    chunk.extend_from_slice(&crc.to_be_bytes());

    let mut out = Vec::with_capacity(src.len() + 21);
    out.extend_from_slice(&src[..ihdr_end]);
    out.extend_from_slice(&chunk);

    // 拷贝 IHDR 之后的块，丢弃全部旧 pHYs
    let mut p = ihdr_end;
    while p + 8 <= src.len() {
        let len = be_u32(&src[p..p + 4]) as usize;
        let end = p.saturating_add(12).saturating_add(len);
        if end > src.len() {
            break;
        }
        let ty = &src[p + 4..p + 8];
        if ty != b"pHYs" {
            out.extend_from_slice(&src[p..end]);
        }
        if ty == b"IEND" {
            if end < src.len() {
                out.extend_from_slice(&src[end..]);
            }
            break;
        }
        p = end;
    }
    // 已有 pHYs 但未命中 IEND 收尾（异常文件）时也要保证尾部不丢
    if !has_phys && p + 8 > src.len() && p < src.len() {
        out.extend_from_slice(&src[p..]);
    }
    out
}

/// 为 JPEG 字节写入 DPI（JFIF 密度，单位英寸）；非 JPEG 输入原样返回。
pub fn set_jpeg_dpi(src: &[u8], dpi: u32) -> Vec<u8> {
    if src.len() < 4 || src[0] != 0xFF || src[1] != 0xD8 {
        return src.to_vec();
    }
    let v = dpi.clamp(1, 0xFFFF) as u16;
    let (vh, vl) = ((v >> 8) as u8, (v & 0xFF) as u8);

    // 已有紧邻 SOI 的 JFIF APP0：原地修补密度
    if src.len() >= 18
        && src[2] == 0xFF
        && src[3] == 0xE0
        && &src[6..11] == b"JFIF\0"
    {
        let mut out = src.to_vec();
        out[13] = 1; // 单位：英寸
        out[14] = vh;
        out[15] = vl;
        out[16] = vh;
        out[17] = vl;
        return out;
    }

    // 无 APP0：在 SOI 之后插入标准 JFIF APP0（无缩略图）
    let app0: [u8; 18] = [
        0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 1, vh, vl, vh, vl, 0x00,
        0x00,
    ];
    let mut out = Vec::with_capacity(src.len() + 18);
    out.extend_from_slice(&src[..2]);
    out.extend_from_slice(&app0);
    out.extend_from_slice(&src[2..]);
    out
}

/// 读取 PNG 的 pHYs（像素/米 → DPI），无 pHYs 返回 None。
pub fn png_dpi(src: &[u8]) -> Option<u32> {
    if src.len() < 8 || src[..4] != PNG_SIGNATURE {
        return None;
    }
    let mut pos = 8usize;
    while pos + 8 <= src.len() {
        let len = be_u32(&src[pos..pos + 4]) as usize;
        let ty = &src[pos + 4..pos + 8];
        let end = pos + 12 + len;
        if end > src.len() {
            return None;
        }
        if ty == b"pHYs" && len >= 9 {
            let ppm = be_u32(&src[pos + 8..pos + 12]);
            let unit = src[pos + 16];
            if unit == 1 {
                return Some((ppm as f32 * 0.0254).round() as u32);
            }
            return Some(ppm);
        }
        if ty == b"IEND" {
            return None;
        }
        pos = end;
    }
    None
}

/// 读取 JPEG 的 JFIF 密度（单位英寸时返回 DPI）。
pub fn jpeg_dpi(src: &[u8]) -> Option<u32> {
    if src.len() < 18 || src[0] != 0xFF || src[1] != 0xD8 {
        return None;
    }
    if src[2] == 0xFF && src[3] == 0xE0 && &src[6..11] == b"JFIF\0" {
        if src[13] != 1 {
            return None;
        }
        let x = u16::from_be_bytes([src[14], src[15]]);
        return Some(x as u32);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn png_bytes() -> Vec<u8> {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(4, 4, Rgb([10, 20, 30]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    fn jpeg_bytes() -> Vec<u8> {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(8, 8, Rgb([200, 100, 50]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();
        buf.into_inner()
    }

    #[test]
    fn png注入后只有一个phys且可回读() {
        let src = png_bytes();
        let out = set_png_dpi(&src, 300);
        assert_eq!(png_dpi(&out), Some(300));
        let count = out
            .windows(4)
            .filter(|w| w == b"pHYs")
            .count();
        assert_eq!(count, 1);
        // 图像仍可解码且尺寸不变
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (4, 4));
    }

    #[test]
    fn png重复注入保持幂等() {
        let once = set_png_dpi(&png_bytes(), 300);
        let twice = set_png_dpi(&once, 300);
        assert_eq!(once, twice);
        assert_eq!(png_dpi(&set_png_dpi(&once, 600)), Some(600));
    }

    #[test]
    fn 非png原样返回() {
        let junk = b"not a png at all".to_vec();
        assert_eq!(set_png_dpi(&junk, 300), junk);
    }

    #[test]
    fn jpeg写入与回读() {
        let out = set_jpeg_dpi(&jpeg_bytes(), 300);
        assert_eq!(jpeg_dpi(&out), Some(300));
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (8, 8));
    }

    #[test]
    fn jpeg无app0时插入标准块() {
        // 去掉 image 写出的 JFIF APP0（构造最小 SOI + EOI）
        let src = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let out = set_jpeg_dpi(&src, 350);
        assert_eq!(&out[..2], &[0xFF, 0xD8]);
        assert_eq!(&out[2..4], &[0xFF, 0xE0]);
        assert_eq!(jpeg_dpi(&out), Some(350));
        assert_eq!(out.len(), src.len() + 18);
    }
}
