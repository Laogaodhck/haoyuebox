//! PDF 矢量文字水印（保留文字层）。
//!
//! 不栅格化重建，而是向每页追加内容流：嵌入按水印文字子集化的 TrueType 字体
//! （CIDFontType2 / Identity-H），用矢量文字绘制水印。原文字与矢量内容保持
//! 可选可搜索，文件增量只有几十 KB。

use std::path::{Path, PathBuf};

use image::RgbaImage;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use crate::ttf_subset::{FontFace, SubsetFont};
use crate::watermark::WatermarkOpts;

const FONT_KEY: &str = "HZWMF";
const GS_KEY: &str = "HZWMG";

struct PageFrame {
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
    rotate: u32,
    wd: f32,
    hd: f32,
}

fn anchor_xy(pos: usize, w: f32, h: f32, mw: f32, mh: f32) -> (f32, f32) {
    let m = (w.min(h) * 0.04).round();
    let col = (pos % 3) as i32;
    let row = (pos / 3) as i32;
    let x = match col {
        0 => m,
        1 => (w - mw) / 2.0,
        _ => w - mw - m,
    };
    let y = match row {
        0 => m,
        1 => (h - mh) / 2.0,
        _ => h - mh - m,
    };
    (x, y)
}

fn tile_points(w: f32, h: f32, mw: f32, mh: f32, cols: usize) -> Vec<(f32, f32)> {
    let cols = cols.clamp(1, 8) as f32;
    let step_x = w / cols;
    let step_y = (step_x * 0.6).max(mh * 1.25).max(1.0);
    let mut pts = Vec::new();
    let mut row = 0usize;
    let mut y = step_y / 2.0;
    while y < h + mh / 2.0 {
        let off = if row % 2 == 1 { step_x / 2.0 } else { 0.0 };
        let mut x = step_x / 2.0 + off;
        while x < w + mw / 2.0 {
            pts.push((x - mw / 2.0, y - mh / 2.0));
            x += step_x;
        }
        row += 1;
        y += step_y;
    }
    pts
}

/// 显示坐标（左下原点，y 向上）到页面内容坐标的变换矩阵 (a,b,c,d,e,f)。
fn display_matrix(f: &PageFrame) -> (f32, f32, f32, f32, f32, f32) {
    match f.rotate {
        90 => (0.0, 1.0, -1.0, 0.0, f.w + f.x0, f.y0),
        180 => (-1.0, 0.0, 0.0, -1.0, f.w + f.x0, f.h + f.y0),
        270 => (0.0, -1.0, 1.0, 0.0, f.x0, f.h + f.y0),
        _ => (1.0, 0.0, 0.0, 1.0, f.x0, f.y0),
    }
}

fn deref<'a>(doc: &'a Document, obj: &'a Object) -> &'a Object {
    doc.dereference(obj).map(|(_, o)| o).unwrap_or(obj)
}

fn inherited<'a>(doc: &'a Document, page_id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut cur = page_id;
    for _ in 0..32 {
        let dict = doc.get_dictionary(cur).ok()?;
        if let Ok(obj) = dict.get(key) {
            return Some(obj);
        }
        cur = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn page_frame(doc: &Document, page_id: ObjectId) -> Result<PageFrame, String> {
    let mb = inherited(doc, page_id, b"MediaBox").ok_or("页面缺少 MediaBox")?;
    let arr = deref(doc, mb)
        .as_array()
        .map_err(|_| "MediaBox 格式错误".to_owned())?;
    if arr.len() < 4 {
        return Err("MediaBox 格式错误".to_owned());
    }
    let val = |o: &Object| -> f32 {
        match o {
            Object::Integer(i) => *i as f32,
            Object::Real(r) => *r,
            _ => 0.0,
        }
    };
    let x0 = val(&arr[0]);
    let y0 = val(&arr[1]);
    let x1 = val(&arr[2]);
    let y1 = val(&arr[3]);
    let w = (x1 - x0).abs();
    let h = (y1 - y0).abs();
    if w < 1.0 || h < 1.0 {
        return Err("页面尺寸无效".to_owned());
    }
    let rot_raw = inherited(doc, page_id, b"Rotate")
        .map(|o| deref(doc, o).as_i64().unwrap_or(0))
        .unwrap_or(0);
    let rotate = rot_raw.rem_euclid(360) as u32;
    let (wd, hd) = if rotate == 90 || rotate == 270 {
        (h, w)
    } else {
        (w, h)
    };
    Ok(PageFrame {
        x0,
        y0,
        w,
        h,
        rotate,
        wd,
        hd,
    })
}

fn effective_resources(doc: &Document, page_id: ObjectId) -> Dictionary {
    let mut cur = page_id;
    for _ in 0..32 {
        let Ok(dict) = doc.get_dictionary(cur) else {
            break;
        };
        if let Ok(obj) = dict.get(b"Resources") {
            if let Ok(d) = deref(doc, obj).as_dict() {
                return d.clone();
            }
            break;
        }
        match dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok()) {
            Some(pid) => cur = pid,
            None => break,
        }
    }
    Dictionary::new()
}

fn sub_dict(doc: &Document, res: &Dictionary, key: &[u8]) -> Dictionary {
    if let Ok(obj) = res.get(key) {
        if let Ok(d) = deref(doc, obj).as_dict() {
            return d.clone();
        }
    }
    Dictionary::new()
}

fn unique_key(dict: &Dictionary, base: &str) -> String {
    if !dict.has(base.as_bytes()) {
        return base.to_owned();
    }
    for i in 1..1000 {
        let k = format!("{base}{i}");
        if !dict.has(k.as_bytes()) {
            return k;
        }
    }
    base.to_owned()
}

fn pdf_string(s: &str) -> Object {
    Object::String(s.as_bytes().to_vec(), StringFormat::Literal)
}

fn hex_utf16(ch: char) -> String {
    let mut buf = [0u16; 2];
    let units = ch.encode_utf16(&mut buf);
    let mut out = String::new();
    for u in units {
        out.push_str(&format!("{u:04X}"));
    }
    out
}

fn build_tounicode(entries: &[(u16, char)]) -> Vec<u8> {
    let mut s = String::new();
    s.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    s.push_str("/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n");
    s.push_str("/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n");
    s.push_str("1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    let mut list: Vec<(u16, char)> = entries.to_vec();
    list.sort_by_key(|e| e.0);
    for chunk in list.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, ch) in chunk {
            s.push_str(&format!("<{gid:04X}> <{}>\n", hex_utf16(*ch)));
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s.into_bytes()
}

fn embed_font(doc: &mut Document, subset: &SubsetFont, face: &FontFace, ps_name: &str) -> ObjectId {
    let upem = face.units_per_em as f32;
    let k = 1000.0 / upem;
    let base = format!("ZHWMAA+{ps_name}");
    let mut w_arr: Vec<Object> = Vec::new();
    let mut gids: Vec<u16> = subset.widths.keys().copied().collect();
    gids.sort_unstable();
    for g in gids {
        let adv = subset.widths.get(&g).copied().unwrap_or(0) as f32;
        let w = (adv * k).round() as i64;
        w_arr.push(Object::Integer(g as i64));
        w_arr.push(Object::Array(vec![Object::Integer(w)]));
    }
    let to_entries: Vec<(u16, char)> = subset.to_unicode.iter().map(|(g, c)| (*g, *c)).collect();
    let tounicode_id = doc.add_object(Stream::new(Dictionary::new(), build_tounicode(&to_entries)));
    let font_len = subset.data.len() as i64;
    let fontfile = Stream::new(dictionary! { "Length1" => font_len }, subset.data.clone())
        .with_compression(false);
    let fontfile_id = doc.add_object(fontfile);
    let bx0 = face.bbox[0] as f32 * k;
    let by0 = face.bbox[1] as f32 * k;
    let bx1 = face.bbox[2] as f32 * k;
    let by1 = face.bbox[3] as f32 * k;
    let asc = face.ascent as f32 * k;
    let desc = face.descent as f32 * k;
    let fd = dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => base.as_str(),
        "Flags" => 4,
        "FontBBox" => vec![Object::Real(bx0), Object::Real(by0), Object::Real(bx1), Object::Real(by1)],
        "ItalicAngle" => 0,
        "Ascent" => Object::Real(asc),
        "Descent" => Object::Real(desc),
        "CapHeight" => Object::Real(asc),
        "StemV" => 80,
        "FontFile2" => fontfile_id,
    };
    let fd_id = doc.add_object(fd);
    let cid_info = dictionary! {
        "Registry" => pdf_string("Adobe"),
        "Ordering" => pdf_string("Identity"),
        "Supplement" => 0,
    };
    let cid_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => base.as_str(),
        "CIDSystemInfo" => Object::Dictionary(cid_info),
        "FontDescriptor" => fd_id,
        "W" => Object::Array(w_arr),
        "DW" => 1000,
        "CIDToGIDMap" => "Identity",
    });
    doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => base.as_str(),
        "Encoding" => "Identity-H",
        "DescendantFonts" => vec![Object::Reference(cid_id)],
        "ToUnicode" => tounicode_id,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_overlay(
    frame: &PageFrame,
    opts: &WatermarkOpts,
    font_key: &str,
    gs_key: &str,
    font_size: f32,
    hex: &str,
    adv_sum: u64,
    face: &FontFace,
) -> String {
    let deg = opts.rotate.rem_euclid(360.0);
    let (sin, cos) = deg.to_radians().sin_cos();
    let upem = face.units_per_em as f32;
    let tw = font_size * adv_sum as f32 / upem;
    let asc = face.ascent.max(1) as f32 * font_size / upem;
    let desc = face.descent.min(-1).abs() as f32 * font_size / upem;
    let hb = (asc + desc).max(font_size * 0.5);
    let rw = tw * cos.abs() + hb * sin.abs();
    let rh = tw * sin.abs() + hb * cos.abs();
    let points: Vec<(f32, f32)> = if opts.pos >= 9 {
        tile_points(frame.wd, frame.hd, rw, rh, opts.cols)
    } else {
        vec![anchor_xy(opts.pos.min(8), frame.wd, frame.hd, rw, rh)]
    };
    let dx0 = -tw / 2.0;
    let dy0 = asc - hb / 2.0;
    let dx = dx0 * cos - dy0 * sin;
    let dy = dx0 * sin + dy0 * cos;
    let (a, b, c, d, e, f) = display_matrix(frame);
    let col = opts.color;
    let mut s = String::new();
    s.push_str("q\n");
    s.push_str(&format!("{a:.5} {b:.5} {c:.5} {d:.5} {e:.3} {f:.3} cm\n"));
    s.push_str(&format!("/{gs_key} gs\n"));
    s.push_str(&format!(
        "{:.4} {:.4} {:.4} rg\n",
        col[0] as f32 / 255.0,
        col[1] as f32 / 255.0,
        col[2] as f32 / 255.0
    ));
    s.push_str("BT\n");
    s.push_str(&format!("/{font_key} {font_size:.2} Tf\n"));
    for (px, py) in points {
        let cx = px + rw / 2.0;
        let cy = py + rh / 2.0;
        let ex = cx + dx;
        let ey = frame.hd - (cy + dy);
        s.push_str(&format!(
            "{cos:.5} {:.5} {sin:.5} {cos:.5} {ex:.3} {ey:.3} Tm\n",
            -sin
        ));
        s.push_str(&format!("<{hex}> Tj\n"));
    }
    s.push_str("ET\nQ\n");
    s
}

/// 候选系统字体（文件路径、PostScript 名称），优先黑体，其次楷体 / 仿宋 / 等线 / 微软雅黑 / Arial。
fn font_candidates() -> Vec<(String, String)> {
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Windows"));
    let fonts = windir.join("Fonts");
    let mut files: Vec<(String, String)> = Vec::new();
    if let Some(p) = std::env::var_os("HAOYUE_PDF_FONT") {
        let path = PathBuf::from(p);
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().replace(' ', ""))
            .unwrap_or_else(|| "SystemFont".to_owned());
        files.push((path.display().to_string(), name));
    }
    for (file, name) in [
        ("simhei.ttf", "SimHei"),
        ("simkai.ttf", "KaiTi"),
        ("simfang.ttf", "FangSong"),
        ("Deng.ttf", "DengXian"),
        ("msyh.ttf", "MicrosoftYaHei"),
        ("arial.ttf", "Arial"),
    ] {
        files.push((fonts.join(file).display().to_string(), name.to_owned()));
    }
    files
}

/// 查找可嵌入的系统 TrueType 字体，优先返回能覆盖 `text` 全部非空白字符的字体；
/// 若没有完全覆盖的字体，则返回首个可解析字体（由水印流程给出缺字提示并回退栅格模式）。
pub fn load_system_font_for(text: &str) -> Result<(Vec<u8>, String), String> {
    let mut first: Option<(Vec<u8>, String)> = None;
    for (path, name) in font_candidates() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(face) = FontFace::parse(bytes.clone()) else {
            continue;
        };
        let covers = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .all(|c| face.glyph_id(c) != 0);
        if covers {
            return Ok((bytes, name));
        }
        if first.is_none() {
            first = Some((bytes, name));
        }
    }
    first.ok_or_else(|| "未找到可嵌入的中文字体（黑体 / 楷体 / 等线等），已回退栅格模式".to_owned())
}

/// 对 PDF 全部页面叠加矢量文字水印（保留文字层），返回（新 PDF 字节, 页数）。
pub fn apply_text_watermark(path: &Path, opts: &WatermarkOpts) -> Result<(Vec<u8>, usize), String> {
    let (bytes, ps_name) = load_system_font_for(opts.text.trim())?;
    apply_text_watermark_with(path, opts, bytes, &ps_name)
}

/// 指定字体字节与 PostScript 名称的版本（便于测试与自定义字体）。
pub fn apply_text_watermark_with(
    path: &Path,
    opts: &WatermarkOpts,
    font_bytes: Vec<u8>,
    ps_name: &str,
) -> Result<(Vec<u8>, usize), String> {
    if opts.mode != 0 {
        return Err("仅文字水印支持保留文字层".to_owned());
    }
    let text = opts.text.trim();
    if text.is_empty() {
        return Err("水印文字为空".to_owned());
    }
    let face = FontFace::parse(font_bytes)?;
    let subset = face.subset(text)?;
    for ch in text.chars() {
        if !ch.is_whitespace() && subset.char_gid.get(&ch).copied().unwrap_or(0) == 0 {
            return Err(format!("字体缺少字符（{ch}）的字形，已回退栅格模式"));
        }
    }
    let mut doc = Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let pages = page_ids.len();
    if pages == 0 {
        return Err("PDF 没有页面".to_owned());
    }
    let font_id = embed_font(&mut doc, &subset, &face, ps_name);
    let opacity = opts.opacity.clamp(0.05, 1.0);
    let gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => Object::Real(opacity),
        "CA" => Object::Real(opacity),
    });
    let mut hex = String::new();
    let mut adv_sum: u64 = 0;
    for ch in text.chars() {
        let gid = subset.char_gid.get(&ch).copied().unwrap_or(0);
        hex.push_str(&format!("{gid:04X}"));
        adv_sum += subset.widths.get(&gid).copied().unwrap_or(0) as u64;
    }
    for page_id in page_ids {
        let frame = page_frame(&doc, page_id)?;
        let short = frame.wd.min(frame.hd);
        let font_size = (short * opts.size_pct.clamp(2, 30) as f32 / 100.0).max(4.0);
        let res = effective_resources(&doc, page_id);
        let fonts = sub_dict(&doc, &res, b"Font");
        let ex_states = sub_dict(&doc, &res, b"ExtGState");
        let font_key = unique_key(&fonts, FONT_KEY);
        let gs_key = unique_key(&ex_states, GS_KEY);
        let content = build_overlay(
            &frame, opts, &font_key, &gs_key, font_size, &hex, adv_sum, &face,
        );
        doc.add_page_contents(page_id, content.into_bytes())
            .map_err(|e| format!("追加页面内容失败：{e}"))?;
        let mut res2 = res;
        let mut fonts2 = fonts;
        fonts2.set(font_key, Object::Reference(font_id));
        res2.set("Font", Object::Dictionary(fonts2));
        let mut gs2 = ex_states;
        gs2.set(gs_key, Object::Reference(gs_id));
        res2.set("ExtGState", Object::Dictionary(gs2));
        if let Ok(obj) = doc.get_object_mut(page_id) {
            if let Ok(dict) = obj.as_dict_mut() {
                dict.set("Resources", Object::Dictionary(res2));
            }
        }
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok((bytes, pages))
}

const IMG_KEY: &str = "HZWMIMG";

/// 把水印图片作为 Image XObject 嵌入文档（带 SMask 透明度），默认 Flate 压缩。
fn embed_image_xobject(doc: &mut Document, mark: &RgbaImage, opacity: f32) -> ObjectId {
    let (w, h) = mark.dimensions();
    let k = opacity.clamp(0.05, 1.0);
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    let mut alpha = Vec::with_capacity(w as usize * h as usize);
    let mut has_alpha = false;
    for px in mark.pixels() {
        rgb.extend_from_slice(&px.0[0..3]);
        let a = (px[3] as f32 * k).round().clamp(0.0, 255.0) as u8;
        if a < 255 {
            has_alpha = true;
        }
        alpha.push(a);
    }
    let smask = if has_alpha {
        let mut sm = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => w as i64,
                "Height" => h as i64,
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => 8,
            },
            alpha,
        );
        let _ = sm.compress();
        Some(doc.add_object(sm))
    } else {
        None
    };
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => w as i64,
        "Height" => h as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
    };
    if let Some(id) = smask {
        dict.set("SMask", id);
    }
    let mut st = Stream::new(dict, rgb);
    let _ = st.compress();
    doc.add_object(st)
}

/// 图片水印叠加内容：每处用 `q cm /Im Do Q` 绘制，位置/旋转/平铺与栅格一致。
fn build_image_overlay(
    frame: &PageFrame,
    opts: &WatermarkOpts,
    img_key: &str,
    mw: f32,
    mh: f32,
) -> String {
    let deg = opts.rotate.rem_euclid(360.0);
    let (sin, cos) = deg.to_radians().sin_cos();
    let rw = mw * cos.abs() + mh * sin.abs();
    let rh = mw * sin.abs() + mh * cos.abs();
    let points: Vec<(f32, f32)> = if opts.pos >= 9 {
        tile_points(frame.wd, frame.hd, rw, rh, opts.cols)
    } else {
        vec![anchor_xy(opts.pos.min(8), frame.wd, frame.hd, rw, rh)]
    };
    // 单位方块 → 页面：缩放 mw×mh 并按顺时针角度旋转
    let a = cos * mw;
    let b = -sin * mw;
    let c = sin * mh;
    let d = cos * mh;
    let (fa, fb, fc, fd, fe, ff) = display_matrix(frame);
    let mut s = String::new();
    s.push_str("q\n");
    s.push_str(&format!(
        "{fa:.5} {fb:.5} {fc:.5} {fd:.5} {fe:.3} {ff:.3} cm\n"
    ));
    for (px, py) in points {
        let cx = px + rw / 2.0;
        let cy = py + rh / 2.0;
        let ex = cx;
        let ey = frame.hd - cy;
        let e = ex - (a * 0.5 + c * 0.5);
        let fx = ey - (b * 0.5 + d * 0.5);
        s.push_str("q\n");
        s.push_str(&format!("{a:.5} {b:.5} {c:.5} {d:.5} {e:.3} {fx:.3} cm\n"));
        s.push_str(&format!("/{img_key} Do\n"));
        s.push_str("Q\n");
    }
    s.push_str("Q\n");
    s
}

/// 对 PDF 全部页面叠加矢量图片水印（保留文字层），返回（新 PDF 字节, 页数）。
pub fn apply_image_watermark(
    path: &Path,
    opts: &WatermarkOpts,
    mark: &RgbaImage,
) -> Result<(Vec<u8>, usize), String> {
    if opts.mode != 1 {
        return Err("仅图片水印支持该叠加方式".to_owned());
    }
    let (sw, sh) = mark.dimensions();
    if sw == 0 || sh == 0 {
        return Err("水印图片尺寸无效".to_owned());
    }
    let mut doc = Document::load(path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let pages = page_ids.len();
    if pages == 0 {
        return Err("PDF 没有页面".to_owned());
    }
    let img_id = embed_image_xobject(&mut doc, mark, opts.opacity.clamp(0.05, 1.0));
    for page_id in page_ids {
        let frame = page_frame(&doc, page_id)?;
        let short = frame.wd.min(frame.hd);
        let mh = (short * opts.scale_pct.clamp(10, 60) as f32 / 100.0).max(4.0);
        let mw = (mh * sw as f32 / sh as f32).max(1.0);
        let res = effective_resources(&doc, page_id);
        let xobjs = sub_dict(&doc, &res, b"XObject");
        let img_key = unique_key(&xobjs, IMG_KEY);
        let content = build_image_overlay(&frame, opts, &img_key, mw, mh);
        doc.add_page_contents(page_id, content.into_bytes())
            .map_err(|e| format!("追加页面内容失败：{e}"))?;
        let mut res2 = res;
        let mut xobjs2 = xobjs;
        xobjs2.set(img_key, Object::Reference(img_id));
        res2.set("XObject", Object::Dictionary(xobjs2));
        if let Ok(obj) = doc.get_object_mut(page_id) {
            if let Ok(dict) = obj.as_dict_mut() {
                dict.set("Resources", Object::Dictionary(res2));
            }
        }
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| format!("写出 PDF 失败：{e}"))?;
    Ok((bytes, pages))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn 矢量文字水印保留原图并嵌入字体子集() {
        let wm_text = "内部资料";
        let Ok((font_bytes, ps)) = load_system_font_for(wm_text) else {
            return;
        };
        let img = RgbaImage::from_pixel(200, 280, Rgba([255, 255, 255, 255]));
        let pdf = crate::pdf::images_to_pdf(&[img], 96.0).unwrap();
        let dir = std::env::temp_dir().join(format!("haoyue-wm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.pdf");
        std::fs::write(&src, &pdf).unwrap();
        let opts = WatermarkOpts {
            text: wm_text.to_owned(),
            opacity: 1.0,
            color: [0, 0, 0],
            pos: 4,
            size_pct: 20,
            rotate: 30.0,
            ..Default::default()
        };
        let (out, pages) = match apply_text_watermark_with(&src, &opts, font_bytes, &ps) {
            Ok(v) => v,
            Err(e) => {
                // 精简/英文 Windows（含 CI）可能无中文字体：应回退栅格模式而非崩溃
                assert!(e.contains("回退栅格模式"), "意外错误: {e}");
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
        };
        assert_eq!(pages, 1);
        assert!(out.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("CIDFontType2"));
        assert!(text.contains("FontFile2"));
        assert!(text.contains("ToUnicode"));
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        let page_id = *doc.get_pages().get(&1).unwrap();
        let content = doc.get_page_content(page_id).unwrap();
        assert!(String::from_utf8_lossy(&content).contains("Tj"));
        let dst = dir.join("out.pdf");
        std::fs::write(&dst, &out).unwrap();
        if let Ok(rendered) = crate::pdf_render::render_pdf(&dst, 72, None) {
            let page = &rendered[0];
            let dark = page.pixels().filter(|p| p[0] < 200 && p[1] < 200).count();
            assert!(dark > 30, "应渲染出水印像素，实际 {dark}");
            if let Ok(dump) = std::env::var("HAOYUE_WM_DUMP") {
                let _ = page.save(dump);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 矢量图片水印嵌入图像对象并保留原页面() {
        let img = RgbaImage::from_pixel(200, 280, Rgba([255, 255, 255, 255]));
        let pdf = crate::pdf::images_to_pdf(&[img], 96.0).unwrap();
        let dir = std::env::temp_dir().join(format!("haoyue-wm-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.pdf");
        std::fs::write(&src, &pdf).unwrap();
        let mark = RgbaImage::from_fn(40, 20, |x, y| {
            if (x + y) % 2 == 0 {
                Rgba([200, 30, 30, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let opts = WatermarkOpts {
            mode: 1,
            opacity: 0.8,
            pos: 4,
            rotate: 20.0,
            scale_pct: 30,
            ..Default::default()
        };
        let (out, pages) = apply_image_watermark(&src, &opts, &mark).unwrap();
        assert_eq!(pages, 1);
        assert!(out.starts_with(b"%PDF-"));
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        let has_smask_img = doc.objects.values().any(|o| {
            o.as_stream()
                .map(|s| {
                    s.dict
                        .get(b"Subtype".as_ref())
                        .and_then(|v| v.as_name())
                        .map(|n| n == b"Image")
                        .unwrap_or(false)
                        && s.dict.has(b"SMask".as_ref())
                })
                .unwrap_or(false)
        });
        assert!(has_smask_img, "应嵌入带透明蒙版的图片 XObject");
        let page_id = *doc.get_pages().get(&1).unwrap();
        let content = doc.get_page_content(page_id).unwrap();
        assert!(String::from_utf8_lossy(&content).contains("Do"));
        let dst = dir.join("out.pdf");
        std::fs::write(&dst, &out).unwrap();
        if let Ok(rendered) = crate::pdf_render::render_pdf(&dst, 72, None) {
            let page = &rendered[0];
            let reddish = page
                .pixels()
                .filter(|p| p[0] > 120 && p[1] < 120 && p[2] < 120)
                .count();
            assert!(reddish > 20, "应渲染出红色水印像素，实际 {reddish}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
