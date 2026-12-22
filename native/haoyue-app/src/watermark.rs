//! 文档水印绘制：文字 / 图片水印、任意角度旋转、九宫格定位与平铺。
//!
//! 只做纯像素处理，与 UI 解耦，方便单测；文档工具里图片与 PDF 逐页都调用这里。

use image::{imageops, Rgba, RgbaImage};

use crate::text;

/// 水印配置（文字或图片二选一，`mode` 0=文字 1=图片）。
#[derive(Debug, Clone)]
pub struct WatermarkOpts {
    /// 0 文字 / 1 图片
    pub mode: usize,
    pub text: String,
    /// 文字字号（占短边百分比，2–30）
    pub size_pct: u32,
    /// 不透明度 0.05–1.0
    pub opacity: f32,
    pub color: [u8; 3],
    /// 0–8 九宫格，9=平铺
    pub pos: usize,
    /// 旋转角度（度，顺时针）
    pub rotate: f32,
    /// 平铺列数（1–8）
    pub cols: usize,
    /// 图片水印缩放（占短边百分比，10–60）
    pub scale_pct: u32,
}

impl Default for WatermarkOpts {
    fn default() -> Self {
        Self {
            mode: 0,
            text: "内部资料".to_owned(),
            size_pct: 8,
            opacity: 0.45,
            color: [120, 120, 120],
            pos: 4,
            rotate: 0.0,
            cols: 4,
            scale_pct: 25,
        }
    }
}

/// 把水印叠加到 `img` 上，返回新图（不修改原图）。
///
/// `image_mark` 仅 `mode==1` 时使用；文字掩码渲染失败返回 `None`。
pub fn apply(
    img: &RgbaImage,
    opts: &WatermarkOpts,
    image_mark: Option<&RgbaImage>,
) -> Option<RgbaImage> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Some(img.clone());
    }
    let short = w.min(h) as f32;
    let opacity = opts.opacity.clamp(0.05, 1.0);
    let mut mark = if opts.mode == 1 {
        let src = image_mark?;
        let target = (short * opts.scale_pct.clamp(10, 60) as f32 / 100.0)
            .round()
            .max(1.0) as u32;
        let (sw, sh) = src.dimensions();
        if sw == 0 || sh == 0 {
            return None;
        }
        let mh = target.max(1);
        let mw = ((sw as f32 * mh as f32 / sh as f32).round() as u32).max(1);
        let resized = imageops::resize(src, mw, mh, imageops::FilterType::Triangle);
        with_opacity(&resized, opacity)
    } else {
        if opts.text.trim().is_empty() {
            return Some(img.clone());
        }
        let mask = text::render_text(&opts.text, 100, true)?;
        let font_px = (short * opts.size_pct.clamp(2, 30) as f32 / 100.0)
            .round()
            .max(8.0);
        let k = font_px / 100.0;
        let sw = ((mask.width() as f32 * k).round() as u32).max(1);
        let sh = ((mask.height() as f32 * k).round() as u32).max(1);
        let resized = imageops::resize(&mask, sw, sh, imageops::FilterType::Triangle);
        tint(&resized, opts.color, opacity)
    };
    if (opts.rotate % 360.0).abs() > 0.01 {
        mark = rotate(&mark, opts.rotate);
    }
    let (mw, mh) = mark.dimensions();
    let points: Vec<(i32, i32)> = if opts.pos >= 9 {
        tile_points(w, h, mw, mh, opts.cols)
    } else {
        let (x, y) = anchor_xy(opts.pos.min(8), w, h, mw, mh);
        vec![(x, y)]
    };
    let mut out = img.clone();
    for (x, y) in points {
        imageops::overlay(&mut out, &mark, x as i64, y as i64);
    }
    Some(out)
}

/// 把掩码/图片按不透明度缩放 alpha。
pub fn with_opacity(src: &RgbaImage, opacity: f32) -> RgbaImage {
    let k = opacity.clamp(0.0, 1.0);
    let mut out = src.clone();
    for px in out.pixels_mut() {
        px[3] = (px[3] as f32 * k).round() as u8;
    }
    out
}

fn tint(mask: &RgbaImage, color: [u8; 3], opacity: f32) -> RgbaImage {
    let mut out = mask.clone();
    let k = opacity.clamp(0.0, 1.0);
    for px in out.pixels_mut() {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
        px[3] = (px[3] as f32 * k).round() as u8;
    }
    out
}

/// 九宫格定位的左上角坐标（边距为短边 4%）。
pub fn anchor_xy(pos: usize, w: u32, h: u32, mw: u32, mh: u32) -> (i32, i32) {
    let m = (w.min(h) as f32 * 0.04).round() as i32;
    let col = (pos % 3) as i32;
    let row = (pos / 3) as i32;
    let x = match col {
        0 => m,
        1 => (w as i32 - mw as i32) / 2,
        _ => w as i32 - mw as i32 - m,
    };
    let y = match row {
        0 => m,
        1 => (h as i32 - mh as i32) / 2,
        _ => h as i32 - mh as i32 - m,
    };
    (x, y)
}

/// 平铺坐标：cols 列、行距取 max(列距×0.6, 块高×1.25)，奇数行横向错位半步。
/// 返回每块的左上角坐标。
pub fn tile_points(w: u32, h: u32, mw: u32, mh: u32, cols: usize) -> Vec<(i32, i32)> {
    let cols = cols.clamp(1, 8) as f32;
    let step_x = w as f32 / cols;
    let step_y = (step_x * 0.6).max(mh as f32 * 1.25).max(1.0);
    let mut pts = Vec::new();
    let mut row = 0usize;
    let mut y = step_y / 2.0;
    while y < h as f32 + mh as f32 / 2.0 {
        let off = if row % 2 == 1 { step_x / 2.0 } else { 0.0 };
        let mut x = step_x / 2.0 + off;
        while x < w as f32 + mw as f32 / 2.0 {
            pts.push((
                (x - mw as f32 / 2.0).round() as i32,
                (y - mh as f32 / 2.0).round() as i32,
            ));
            x += step_x;
        }
        row += 1;
        y += step_y;
    }
    pts
}

/// 顺时针旋转任意角度（双线性采样，越界透明）。
pub fn rotate(src: &RgbaImage, degrees: f32) -> RgbaImage {
    let norm = (degrees % 360.0 + 360.0) % 360.0;
    if norm.abs() < 0.01 || (norm - 360.0).abs() < 0.01 {
        return src.clone();
    }
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return src.clone();
    }
    if (norm - 90.0).abs() < 0.01 {
        return text::rotate90(src);
    }
    if (norm - 180.0).abs() < 0.01 {
        return imageops::rotate180(src);
    }
    if (norm - 270.0).abs() < 0.01 {
        return imageops::rotate270(src);
    }
    let rad = norm.to_radians();
    let (sin, cos) = rad.sin_cos();
    let (wf, hf) = (w as f32, h as f32);
    let nw = (wf * cos.abs() + hf * sin.abs()).ceil().max(1.0) as u32;
    let nh = (wf * sin.abs() + hf * cos.abs()).ceil().max(1.0) as u32;
    let mut out = RgbaImage::from_pixel(nw, nh, Rgba([0, 0, 0, 0]));
    let cx = wf / 2.0;
    let cy = hf / 2.0;
    for y in 0..nh {
        for x in 0..nw {
            let dx = x as f32 + 0.5 - nw as f32 / 2.0;
            let dy = y as f32 + 0.5 - nh as f32 / 2.0;
            // 顺时针旋转的逆映射
            let sx = cos * dx + sin * dy + cx - 0.5;
            let sy = -sin * dx + cos * dy + cy - 0.5;
            if sx < -1.0 || sy < -1.0 || sx > wf || sy > hf {
                continue;
            }
            if let Some(px) = sample_bilinear(src, sx, sy) {
                out.put_pixel(x, y, px);
            }
        }
    }
    out
}

fn sample_bilinear(src: &RgbaImage, x: f32, y: f32) -> Option<Rgba<u8>> {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let get = |ix: i32, iy: i32| -> [f32; 4] {
        if ix < 0 || iy < 0 || ix >= w as i32 || iy >= h as i32 {
            return [0.0; 4];
        }
        let p = src.get_pixel(ix as u32, iy as u32);
        [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
    };
    let (p00, p10, p01, p11) = (
        get(x0, y0),
        get(x0 + 1, y0),
        get(x0, y0 + 1),
        get(x0 + 1, y0 + 1),
    );
    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = p00[c] * (1.0 - fx) + p10[c] * fx;
        let bot = p01[c] * (1.0 - fx) + p11[c] * fx;
        let v = top * (1.0 - fy) + bot * fy;
        out[c] = v.round().clamp(0.0, 255.0) as u8;
    }
    Some(Rgba(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 平铺坐标覆盖整页且奇偶行错位() {
        let pts = tile_points(400, 300, 80, 40, 4);
        // 4 列至少 4 张/行，多行
        assert!(pts.len() >= 8, "tile points: {}", pts.len());
        // 第二行相对第一行横向偏移约半列（50px）
        let row0: Vec<_> = pts.iter().filter(|(_, y)| *y == pts[0].1).collect();
        let next_y = pts.iter().map(|(_, y)| *y).find(|y| *y > pts[0].1).unwrap();
        let row1: Vec<_> = pts.iter().filter(|(_, y)| *y == next_y).collect();
        assert!(row0.len() >= 2 && !row1.is_empty());
        let dx = row1[0].0 - row0[0].0;
        assert!(dx > 0, "错位方向应向右: {dx}");
    }

    #[test]
    fn 旋转九十度交换宽高() {
        let mut img = RgbaImage::from_pixel(4, 2, Rgba([0, 0, 0, 255]));
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        let r = rotate(&img, 90.0);
        assert_eq!(r.dimensions(), (2, 4));
        // 左上角顺时针 90° 应转到右上角
        assert_eq!(r.get_pixel(1, 0)[0], 255);
    }

    #[test]
    fn 不透明度缩放alpha() {
        let img = RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 200]));
        let out = with_opacity(&img, 0.5);
        assert_eq!(out.get_pixel(0, 0)[3], 100);
    }

    #[test]
    fn 九宫格四角贴边距() {
        let (x, y) = anchor_xy(0, 500, 300, 100, 40);
        assert_eq!(x, 12);
        assert_eq!(y, 12);
        let (x, y) = anchor_xy(8, 500, 300, 100, 40);
        assert_eq!(x, 500 - 100 - 12);
        assert_eq!(y, 300 - 40 - 12);
    }
}
