//! PDF 工具：图片转 PDF、PDF 合并 / 拆分 / 旋转。
//!
//! 图片转 PDF 手写最小 PDF 结构（JPEG 直接以 DCTDecode 嵌入，体积最小）；
//! PDF 合并 / 拆分 / 旋转用 lopdf 直接搬运页面对象，不重新栅格化，画质无损。

use std::path::{Path, PathBuf};

use haoyue_core::encode;
use image::{ImageEncoder, RgbaImage};

/// 图片转 PDF 的纸张模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfPaper {
    /// 每页按图片自身尺寸（像素 / DPI）定页大小
    Image,
    /// A4 适印（按图片方向自动横竖，缩放居中并留 8% 白边）
    A4,
}

/// 把多张图片按顺序写成一个 PDF（每页一张，按 DPI 定页面尺寸）。
pub fn images_to_pdf(images: &[RgbaImage], dpi: f32) -> Result<Vec<u8>, String> {
    images_to_pdf_with(images, dpi, PdfPaper::Image, 92)
}

/// 图片转 PDF，可指定纸张模式与 JPEG 质量。
pub fn images_to_pdf_with(
    images: &[RgbaImage],
    dpi: f32,
    paper: PdfPaper,
    quality: u8,
) -> Result<Vec<u8>, String> {
    if images.is_empty() {
        return Err("没有可转换的图片".to_owned());
    }
    let quality = quality.clamp(40, 100);
    let a4_w = 595.28_f32;
    let a4_h = 841.89_f32;
    let mut jpegs = Vec::with_capacity(images.len());
    for img in images {
        let rgb = flatten(img);
        let mut buf = Vec::new();
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
        enc.write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| format!("JPEG 编码失败：{e}"))?;
        jpegs.push((buf, rgb.width(), rgb.height()));
    }

    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let push = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, s: &str| {
        offsets.push(out.len());
        out.extend_from_slice(s.as_bytes());
    };
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    // 对象编号：1=Catalog, 2=Pages, 之后每页 3 个对象（Page / Contents / Image）
    let n = jpegs.len();
    let mut objects: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut kids = String::new();
    for (i, _item) in jpegs.iter().enumerate() {
        let page_id = 3 + i * 3;
        kids.push_str(&format!("{page_id} 0 R "));
    }

    let page_w = |(_, w, h): &(Vec<u8>, u32, u32)| -> f32 {
        match paper {
            PdfPaper::Image => *w as f32 / dpi * 72.0,
            PdfPaper::A4 => {
                if *w > *h {
                    a4_h
                } else {
                    a4_w
                }
            }
        }
    };
    let page_h = |(_, w, h): &(Vec<u8>, u32, u32)| -> f32 {
        match paper {
            PdfPaper::Image => *h as f32 / dpi * 72.0,
            PdfPaper::A4 => {
                if *w > *h {
                    a4_w
                } else {
                    a4_h
                }
            }
        }
    };

    objects.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    objects.push((
        2,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids, n).into_bytes(),
    ));

    for (i, item) in jpegs.iter().enumerate() {
        let base = 3 + i * 3;
        let (data, w, h) = item;
        let pw = page_w(item);
        let ph = page_h(item);
        // 图片在页面上的落位（pt）
        let (dw, dh, dx, dy) = match paper {
            PdfPaper::Image => (pw, ph, 0.0_f32, 0.0_f32),
            PdfPaper::A4 => {
                let r = ((pw * 0.92) / *w as f32).min((ph * 0.92) / *h as f32);
                let dw = *w as f32 * r;
                let dh = *h as f32 * r;
                (dw, dh, (pw - dw) / 2.0, (ph - dh) / 2.0)
            }
        };
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] \
             /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
            base + 2,
            base + 1
        );
        objects.push((base, page.into_bytes()));

        let content = format!("q\n{dw:.2} 0 0 {dh:.2} {dx:.2} {dy:.2} cm\n/Im0 Do\nQ\n");
        objects.push((
            base + 1,
            format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                content.len(),
                content
            )
            .into_bytes(),
        ));

        let mut img_obj = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            data.len()
        )
        .into_bytes();
        img_obj.extend_from_slice(data);
        img_obj.extend_from_slice(b"\nendstream");
        objects.push((base + 2, img_obj));
    }

    for (id, body) in objects {
        push(&mut out, &mut offsets, &format!("{} 0 obj\n", id));
        out.extend_from_slice(&body);
        out.extend_from_slice(b"\nendobj\n");
    }

    let xref_pos = out.len();
    let count = 3 + n * 3;
    let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", count);
    for off in &offsets {
        xref.push_str(&format!("{:010} 00000 n \n", off));
    }
    out.extend_from_slice(xref.as_bytes());
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            count, xref_pos
        )
        .as_bytes(),
    );
    Ok(out)
}

fn flatten(img: &RgbaImage) -> image::RgbImage {
    let mut rgb = image::RgbImage::new(img.width(), img.height());
    for (dst, src) in rgb.pixels_mut().zip(img.pixels()) {
        let a = src[3] as f32 / 255.0;
        for c in 0..3 {
            dst[c] = (src[c] as f32 * a + 255.0 * (1.0 - a))
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    rgb
}

/// 合并多个 PDF（直接搬运页面，画质无损）。
pub fn merge_pdfs(paths: &[PathBuf]) -> Result<Vec<u8>, String> {
    use lopdf::{dictionary, Document, Object};
    if paths.is_empty() {
        return Err("请选择要合并的 PDF".to_owned());
    }
    let mut merged = Document::with_version("1.6");
    let pages_id = merged.new_object_id();
    let mut pages: Vec<Object> = Vec::new();
    // 对象编号从 2 起，1 号留给合并后的 Pages 树，避免与源文档对象撞号
    let mut next_id: u32 = 2;

    for path in paths {
        let mut src =
            Document::load(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        src.renumber_objects_with(next_id);
        next_id = src.max_id + 1;
        let mut copied_pages = Vec::new();
        for (_, page_id) in src.get_pages() {
            if let Ok(obj) = src.get_object(page_id) {
                if let Ok(dict) = obj.as_dict() {
                    let mut dict = dict.clone();
                    dict.set("Parent", pages_id);
                    copied_pages.push(dict);
                }
            }
        }
        for (id, obj) in src.objects {
            merged.objects.insert(id, obj);
        }
        merged.max_id = merged.max_id.max(next_id);
        for dict in copied_pages {
            let id = merged.add_object(Object::Dictionary(dict));
            pages.push(Object::Reference(id));
        }
    }
    if pages.is_empty() {
        return Err("这些 PDF 没有可用页面".to_owned());
    }
    let count = pages.len() as i64;
    merged.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => pages,
            "Count" => count,
        }),
    );
    let catalog_id = merged.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    merged.trailer.set("Root", catalog_id);
    merged.compress();
    let mut out = Vec::new();
    merged
        .save_to(&mut out)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok(out)
}

/// 读取 PDF 页数。
pub fn page_count(path: &Path) -> Result<u32, String> {
    let doc = lopdf::Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    Ok(doc.get_pages().len() as u32)
}

/// 读取全部页面的显示尺寸（单位 pt，已计入 /Rotate 与继承的 MediaBox）。
pub fn page_sizes_pt(path: &Path) -> Result<Vec<(f32, f32)>, String> {
    let doc = lopdf::Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let mut out = Vec::new();
    for (_, page_id) in doc.get_pages() {
        out.push(page_size_pt(&doc, page_id).unwrap_or((595.28, 841.89)));
    }
    Ok(out)
}

fn page_size_pt(doc: &lopdf::Document, page_id: lopdf::ObjectId) -> Option<(f32, f32)> {
    let mut cur = page_id;
    let mut mb: Option<Vec<f32>> = None;
    let mut rot: i64 = 0;
    let mut have_rot = false;
    for _ in 0..32 {
        let dict = doc.get_dictionary(cur).ok()?;
        if mb.is_none() {
            if let Ok(obj) = dict.get(b"MediaBox") {
                let resolved = doc.dereference(obj).map(|(_, o)| o).unwrap_or(obj);
                if let Ok(arr) = resolved.as_array() {
                    let v: Vec<f32> = arr
                        .iter()
                        .map(|o| match o {
                            lopdf::Object::Integer(i) => *i as f32,
                            lopdf::Object::Real(r) => *r,
                            _ => 0.0,
                        })
                        .collect();
                    if v.len() >= 4 {
                        mb = Some(v);
                    }
                }
            }
        }
        if !have_rot {
            if let Ok(obj) = dict.get(b"Rotate") {
                let resolved = doc.dereference(obj).map(|(_, o)| o).unwrap_or(obj);
                if let Ok(r) = resolved.as_i64() {
                    rot = r;
                    have_rot = true;
                }
            }
        }
        match dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok()) {
            Some(pid) => cur = pid,
            None => break,
        }
    }
    let mb = mb?;
    let w = (mb[2] - mb[0]).abs();
    let h = (mb[3] - mb[1]).abs();
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let rot = rot.rem_euclid(360);
    if rot == 90 || rot == 270 {
        Some((h, w))
    } else {
        Some((w, h))
    }
}

/// 解析页码范围表达式，如 `1-3,5,8-`。
pub fn parse_ranges(expr: &str, total: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for part in expr.split([',', '，', ' ']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let start = a.trim().parse::<u32>().unwrap_or(1).max(1);
            let end = if b.trim().is_empty() {
                total
            } else {
                b.trim().parse::<u32>().unwrap_or(total).min(total)
            };
            for p in start..=end.max(start) {
                if p <= total {
                    out.push(p);
                }
            }
        } else if let Ok(p) = part.parse::<u32>() {
            if p >= 1 && p <= total {
                out.push(p);
            }
        }
    }
    out.dedup();
    out
}

/// 提取指定页生成新 PDF。
pub fn extract_pages(path: &Path, pages: &[u32]) -> Result<Vec<u8>, String> {
    use lopdf::{dictionary, Document, Object};
    let mut src = Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    // 源对象编号整体后移，1 号留给新 Pages 树
    src.renumber_objects_with(2);
    let mapping = src.get_pages();
    if mapping.is_empty() {
        return Err("PDF 没有页面".to_owned());
    }
    let mut out = Document::with_version("1.6");
    let pages_id = out.new_object_id();
    let mut kids = Vec::new();
    for number in pages {
        let Some(page_id) = mapping.get(number) else {
            continue;
        };
        if let Ok(obj) = src.get_object_mut(*page_id) {
            if let Ok(dict) = obj.as_dict_mut() {
                dict.set("Parent", pages_id);
            }
        }
        // 直接复用源对象编号搬运
        for (id, obj) in src.objects.clone() {
            out.objects.entry(id).or_insert(obj);
        }
        let _ = page_id;
        kids.push(Object::Reference(*page_id));
    }
    if kids.is_empty() {
        return Err("页码范围无效".to_owned());
    }
    out.max_id = src.max_id + 8;
    let count = kids.len() as i64;
    out.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
        }),
    );
    let catalog_id = out.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    out.trailer.set("Root", catalog_id);
    let mut bytes = Vec::new();
    out.save_to(&mut bytes)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok(bytes)
}

/// 旋转指定页（90 的整数倍，累加到 `/Rotate`）。
pub fn rotate_pages(path: &Path, degrees: i64) -> Result<Vec<u8>, String> {
    let mut doc = lopdf::Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let pages: Vec<_> = doc.get_pages().values().copied().collect();
    for page_id in pages {
        if let Ok(obj) = doc.get_object_mut(page_id) {
            if let Ok(dict) = obj.as_dict_mut() {
                let current = dict
                    .get(b"Rotate".as_ref())
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0);
                dict.set("Rotate", (current + degrees).rem_euclid(360));
            }
        }
    }
    // 旋转后需要重新计算页面框：lopdf 不自动处理，交给阅读器按 /Rotate 渲染
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok(bytes)
}

/// 压缩 PDF：把内嵌图片重新编码为低质量 / 小尺寸 JPEG。
///
/// 返回（压缩后字节, 重编码图片张数）。文字与矢量内容原样保留。
pub fn compress_pdf(path: &Path, quality: u8, max_edge: u32) -> Result<(Vec<u8>, usize), String> {
    let mut doc = lopdf::Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let ids: Vec<lopdf::ObjectId> = doc.objects.keys().copied().collect();
    let mut changed = 0;
    for id in ids {
        let Ok(obj) = doc.get_object_mut(id) else {
            continue;
        };
        let Ok(stream) = obj.as_stream_mut() else {
            continue;
        };
        let is_image = stream
            .dict
            .get(b"Subtype".as_ref())
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"Image")
            .unwrap_or(false);
        if !is_image {
            continue;
        }
        let filter = stream
            .dict
            .get(b"Filter".as_ref())
            .ok()
            .map(|o| format!("{o:?}"))
            .unwrap_or_default();
        let raw = if filter.contains("DCTDecode") {
            stream.content.clone()
        } else if filter.is_empty() || filter.contains("FlateDecode") {
            match stream.decompressed_content() {
                Ok(bytes) => bytes,
                Err(_) => continue,
            }
        } else {
            continue;
        };
        let Some(img) = decode_pdf_image(stream, &raw) else {
            continue;
        };
        let resized = encode::limit_edge(&img, max_edge.max(320));
        let mut jpeg = Vec::new();
        let rgb = flatten(&resized);
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(
            std::io::Cursor::new(&mut jpeg),
            quality.clamp(30, 95),
        );
        if enc.encode_image(&rgb).is_err() {
            continue;
        }
        let (w, h) = resized.dimensions();
        stream.set_content(jpeg);
        let dict = &mut stream.dict;
        dict.set("Width", w as i64);
        dict.set("Height", h as i64);
        dict.set("Filter", lopdf::Object::Name(b"DCTDecode".to_vec()));
        dict.set("ColorSpace", lopdf::Object::Name(b"DeviceRGB".to_vec()));
        dict.set("BitsPerComponent", 8);
        dict.remove(b"DecodeParms".as_ref());
        dict.remove(b"Decode".as_ref());
        changed += 1;
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok((bytes, changed))
}

/// 按页码表达式提取指定页为新 PDF，表达式留空表示全部页。
///
/// 返回（新 PDF 字节, 实际提取页码）。
pub fn extract_by_ranges(path: &Path, expr: &str) -> Result<(Vec<u8>, Vec<u32>), String> {
    let total = page_count(path)?;
    if total == 0 {
        return Err("PDF 没有页面".to_owned());
    }
    let pages = if expr.trim().is_empty() {
        (1..=total).collect::<Vec<u32>>()
    } else {
        parse_ranges(expr, total)
    };
    if pages.is_empty() {
        return Err("页码范围无效".to_owned());
    }
    let bytes = extract_pages(path, &pages)?;
    Ok((bytes, pages))
}

/// 提取 PDF 文本（解析内容流 Tj/TJ 与字体编码 / ToUnicode）。
///
/// `pages` 为 None 时提取全部页；单页失败跳过，全部失败才报错。
pub fn extract_text(path: &Path, pages: Option<&[u32]>) -> Result<String, String> {
    let doc = lopdf::Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF 没有页面".to_owned());
    }
    let selected: Vec<u32> = match pages {
        Some(list) if !list.is_empty() => list
            .iter()
            .copied()
            .filter(|p| *p >= 1 && *p <= total)
            .collect(),
        _ => (1..=total).collect(),
    };
    if selected.is_empty() {
        return Err("页码范围无效".to_owned());
    }
    let mut out = String::new();
    let mut first_err: Option<String> = None;
    for page in &selected {
        match doc.extract_text(&[*page]) {
            Ok(chunk) => {
                let trimmed = chunk.trim_end();
                if !trimmed.is_empty() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(trimmed);
                    out.push('\n');
                }
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(format!("第 {page} 页提取失败：{e}"));
                }
            }
        }
    }
    if out.trim().is_empty() {
        if let Some(e) = first_err {
            return Err(e);
        }
        return Ok(String::new());
    }
    Ok(out)
}

/// 把 PDF 内嵌图片流解成 RGBA：JPEG 直接解码，未压缩/Flate 的按 8 位 RGB/灰度拼装。
fn decode_pdf_image(stream: &lopdf::Stream, raw: &[u8]) -> Option<RgbaImage> {
    if let Ok(img) = image::load_from_memory_with_format(raw, image::ImageFormat::Jpeg) {
        return Some(img.to_rgba8());
    }
    let w = stream.dict.get(b"Width".as_ref()).ok()?.as_i64().ok()? as u32;
    let h = stream.dict.get(b"Height".as_ref()).ok()?.as_i64().ok()? as u32;
    let gray = stream
        .dict
        .get(b"ColorSpace".as_ref())
        .ok()
        .and_then(|o| o.as_name().ok())
        .map(|n| n == b"DeviceGray")
        .unwrap_or(false);
    if w == 0 || h == 0 || w > 20000 || h > 20000 {
        return None;
    }
    let channels = if gray { 1 } else { 3 };
    if raw.len() < (w * h) as usize * channels {
        return None;
    }
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) as usize) * channels;
            let px = if gray {
                let v = raw[i];
                image::Rgba([v, v, v, 255])
            } else {
                image::Rgba([raw[i], raw[i + 1], raw[i + 2], 255])
            };
            out.put_pixel(x, y, px);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 页码范围解析() {
        assert_eq!(parse_ranges("1-3,5", 8), vec![1, 2, 3, 5]);
        assert_eq!(parse_ranges("2-", 4), vec![2, 3, 4]);
        assert_eq!(parse_ranges("9", 4), Vec::<u32>::new());
    }

    #[test]
    fn 图片转pdf结构可识别() {
        let img = RgbaImage::from_pixel(60, 40, image::Rgba([200, 120, 80, 255]));
        let pdf = images_to_pdf(&[img], 300.0).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.windows(5).any(|w| w == b"%%EOF"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Subtype /Image"));
        assert!(text.contains("/Count 1"));
    }

    #[test]
    fn 图片转a4适印pdf() {
        // 竖图 → A4 竖页；横图 → A4 横页
        let portrait = RgbaImage::from_pixel(200, 300, image::Rgba([10, 20, 30, 255]));
        let pdf = images_to_pdf_with(&[portrait], 300.0, PdfPaper::A4, 85).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/MediaBox [0 0 595.28 841.89]"));
        let landscape = RgbaImage::from_pixel(300, 200, image::Rgba([10, 20, 30, 255]));
        let pdf = images_to_pdf_with(&[landscape], 300.0, PdfPaper::A4, 85).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/MediaBox [0 0 841.89 595.28]"));
    }

    #[test]
    fn pdf压缩重编码内嵌图片() {
        // 造一张 800×600 的渐变图，再压缩到 1600 上限以内（此处尺寸不变，重编码生效）
        let mut img = RgbaImage::new(800, 600);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255]);
        }
        let pdf = images_to_pdf(&[img], 300.0).unwrap();
        let dir = std::env::temp_dir().join("haoyue-pdf-test");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.pdf");
        std::fs::write(&src, &pdf).unwrap();
        let (out, images) = compress_pdf(&src, 60, 1600).unwrap();
        assert_eq!(images, 1, "应重编码 1 张图片");
        assert!(out.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("/DCTDecode"));
        assert!(!text.contains("/FlateDecode /Width"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 提取pdf文本与按页提取() {
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let content = b"BT /F1 12 Tf 72 720 Td (Hello PDF) Tj ET".to_vec();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 300.into(), 300.into()],
            "Contents" => content_id,
            "Resources" => dictionary! {
                "Font" => dictionary! { "F1" => font_id },
            },
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page_id)],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog);
        let mut pdf = Vec::new();
        doc.save_to(&mut pdf).unwrap();
        let dir = std::env::temp_dir().join(format!("haoyue-pdf-txt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let empty = dir.join("text.pdf");
        std::fs::write(&empty, &pdf).unwrap();
        let text = extract_text(&empty, None).unwrap();
        assert!(text.contains("Hello PDF"), "got: {text:?}");
        let (bytes, pages) = extract_by_ranges(&empty, "1").unwrap();
        assert_eq!(pages, vec![1]);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(extract_by_ranges(&empty, "5").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
