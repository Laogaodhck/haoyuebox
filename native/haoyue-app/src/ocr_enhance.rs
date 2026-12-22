//! OCR 图像增强：低光照对比度拉伸、锐化与倾斜纠偏。
//!
//! 纯本地 CPU 处理，输入输出都是 RGBA 图：
//! 1. 逐通道 2%/98% 分位对比度拉伸（暗光、灰雾照片）；
//! 2. 3×3 非锐化掩模（提升笔画边缘）；
//! 3. 投影剖面方差估计倾斜角（±8° 粗扫 1° + 细化 0.25°），
//!    再按剪切变换纠偏（逐列平移，无横向重采样损失）。

use image::{Rgba, RgbaImage};

/// 一键增强（按需调用，失败时原样返回）。
pub fn enhance(src: &RgbaImage) -> RgbaImage {
    let mut img = src.clone();
    stretch_contrast(&mut img);
    unsharp(&mut img, 0.6);
    if let Some(angle) = estimate_skew(&img) {
        if angle.abs() >= 0.5 {
            img = deskew(&img, angle);
        }
    }
    img
}

fn luma(p: &Rgba<u8>) -> u8 {
    ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8
}

/// 逐通道按 2%/98% 分位拉伸对比度。
fn stretch_contrast(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let n = (w as usize) * (h as usize);
    if n == 0 {
        return;
    }
    let step = (n / 200_000).max(1);
    let mut hist = [[0u32; 256]; 3];
    let mut total = 0u32;
    for (i, px) in img.pixels().enumerate() {
        if i % step != 0 {
            continue;
        }
        for c in 0..3 {
            hist[c][px[c] as usize] += 1;
        }
        total += 1;
    }
    if total < 16 {
        return;
    }
    let lo_t = (total as f32 * 0.02) as u32;
    let hi_t = (total as f32 * 0.98) as u32;
    for c in 0..3 {
        let mut acc = 0u32;
        let mut lo = 0usize;
        for (v, &h) in hist[c].iter().enumerate() {
            acc += h;
            if acc >= lo_t {
                lo = v;
                break;
            }
        }
        acc = 0;
        let mut hi = 255usize;
        for (v, &h) in hist[c].iter().enumerate() {
            acc += h;
            if acc >= hi_t {
                hi = v;
                break;
            }
        }
        // 对比度已经足够或近乎纯色时不动
        if hi <= lo || hi - lo < 16 {
            continue;
        }
        let scale = 255.0 / (hi - lo) as f32;
        let lut: Vec<u8> = (0..256)
            .map(|v| {
                let x = (v as f32 - lo as f32) * scale;
                x.round().clamp(0.0, 255.0) as u8
            })
            .collect();
        for px in img.pixels_mut() {
            px[c] = lut[px[c] as usize];
        }
    }
}

/// 非锐化掩模（3×3 盒式模糊 + 原图叠加），提升笔画边缘。
fn unsharp(img: &mut RgbaImage, amount: f32) {
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return;
    }
    let src = img.clone();
    let at = |x: i32, y: i32, c: usize| -> f32 {
        let xx = x.clamp(0, w as i32 - 1) as u32;
        let yy = y.clamp(0, h as i32 - 1) as u32;
        src.get_pixel(xx, yy)[c] as f32
    };
    for y in 0..h {
        for x in 0..w {
            let xi = x as i32;
            let yi = y as i32;
            let mut px = *src.get_pixel(x, y);
            for c in 0..3 {
                let blur = (at(xi - 1, yi - 1, c)
                    + at(xi, yi - 1, c)
                    + at(xi + 1, yi - 1, c)
                    + at(xi - 1, yi, c)
                    + at(xi, yi, c)
                    + at(xi + 1, yi, c)
                    + at(xi - 1, yi + 1, c)
                    + at(xi, yi + 1, c)
                    + at(xi + 1, yi + 1, c))
                    / 9.0;
                let v = px[c] as f32 + amount * (px[c] as f32 - blur);
                px[c] = v.round().clamp(0.0, 255.0) as u8;
            }
            img.put_pixel(x, y, px);
        }
    }
}

fn otsu(gray: &[u8]) -> u8 {
    let mut hist = [0u32; 256];
    for &v in gray {
        hist[v as usize] += 1;
    }
    let total = gray.len() as f64;
    let sum: f64 = hist
        .iter()
        .enumerate()
        .map(|(t, &c)| t as f64 * c as f64)
        .sum();
    let mut sum_b = 0.0f64;
    let mut w_b = 0.0f64;
    let mut best = -1.0f64;
    let mut thr = 128u8;
    for (t, &c) in hist.iter().enumerate() {
        w_b += c as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += t as f64 * c as f64;
        let m_b = sum_b / w_b;
        let m_f = (sum - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            thr = t as u8;
        }
    }
    thr
}

/// 投影剖面方差估计文字倾斜角（度）。返回 a 满足 y ≈ y0 + (x-x0)·tan(a)。
fn estimate_skew(img: &RgbaImage) -> Option<f32> {
    let (w, h) = img.dimensions();
    if w < 32 || h < 32 {
        return None;
    }
    let scale = (600.0 / w.max(h) as f32).min(1.0);
    let sw = ((w as f32 * scale).round() as usize).max(8);
    let sh = ((h as f32 * scale).round() as usize).max(8);
    let mut gray = vec![0u8; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let sx = ((x as f32 / scale) as u32).min(w - 1);
            let sy = ((y as f32 / scale) as u32).min(h - 1);
            gray[y * sw + x] = luma(img.get_pixel(sx, sy));
        }
    }
    let thr = otsu(&gray);
    let mut ink = Vec::new();
    for (i, &v) in gray.iter().enumerate() {
        if v <= thr {
            ink.push(i);
        }
    }
    if ink.len() < 50 {
        return None;
    }
    let cx = sw as f32 / 2.0;
    let score = |deg: f32| -> f32 {
        let tan = deg.to_radians().tan();
        let span = (tan.abs() * sw as f32).ceil() as i32 + 2;
        let rows_len = (sh as i32 + span) as usize;
        let mut rows = vec![0u32; rows_len];
        for &idx in &ink {
            let y = (idx / sw) as i32;
            let x = (idx % sw) as i32;
            let yy = (y as f32 + (x as f32 - cx) * tan).round() as i32 + (span >> 1);
            let yy = yy.clamp(0, rows_len as i32 - 1) as usize;
            rows[yy] += 1;
        }
        let mean = rows.iter().map(|&v| v as f32).sum::<f32>() / rows_len as f32;
        rows.iter()
            .map(|&v| {
                let d = v as f32 - mean;
                d * d
            })
            .sum()
    };
    let mut best_deg = 0.0f32;
    let mut best = -1.0f32;
    let mut deg = -8.0f32;
    while deg <= 8.0 + 1e-4 {
        let s = score(deg);
        if s > best {
            best = s;
            best_deg = deg;
        }
        deg += 1.0;
    }
    let center = best_deg;
    let mut fine = center - 0.75;
    while fine <= center + 0.75 + 1e-4 {
        let s = score(fine);
        if s > best {
            best = s;
            best_deg = fine;
        }
        fine += 0.25;
    }
    Some(best_deg)
}

/// 剪切纠偏：out(x, y) = src(x, y - (x-cx)·tan(a))。
fn deskew(src: &RgbaImage, angle: f32) -> RgbaImage {
    let (w, h) = src.dimensions();
    let tan = angle.to_radians().tan();
    let cx = w as f32 / 2.0;
    let white = Rgba([255, 255, 255, 255]);
    let mut out = RgbaImage::from_pixel(w, h, white);
    for x in 0..w {
        let shift = (x as f32 - cx) * tan;
        for y in 0..h {
            let sy = y as f32 - shift;
            let y0 = sy.floor() as i32;
            let frac = sy - y0 as f32;
            let y1 = y0 + 1;
            let p0 = (0..h as i32)
                .contains(&y0)
                .then(|| *src.get_pixel(x, y0 as u32));
            let p1 = (0..h as i32)
                .contains(&y1)
                .then(|| *src.get_pixel(x, y1 as u32));
            let px = match (p0, p1) {
                (Some(a), Some(b)) => {
                    let mut c = Rgba([255, 255, 255, 255]);
                    for ch in 0..3 {
                        c[ch] = (a[ch] as f32 * (1.0 - frac) + b[ch] as f32 * frac)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                    c
                }
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => continue,
            };
            out.put_pixel(x, y, px);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 低对比度图片会被拉伸() {
        // 一张灰度只在 100..140 之间的图，增强后应覆盖更宽范围
        let mut img = RgbaImage::new(80, 60);
        for (x, _y, px) in img.enumerate_pixels_mut() {
            let v = 100 + (x % 41) as u8;
            *px = Rgba([v, v, v, 255]);
        }
        let out = enhance(&img);
        let min = out.pixels().map(|p| p[0]).min().unwrap();
        let max = out.pixels().map(|p| p[0]).max().unwrap();
        assert!(max - min > 60, "对比度应被拉伸：{min}..{max}");
    }

    #[test]
    fn 纯白图片增强不变() {
        let img = RgbaImage::from_pixel(40, 40, Rgba([255, 255, 255, 255]));
        let out = enhance(&img);
        assert_eq!(out.get_pixel(20, 20)[0], 255);
    }
}
