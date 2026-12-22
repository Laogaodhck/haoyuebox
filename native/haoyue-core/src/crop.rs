//! 规格裁剪的几何计算。
//!
//! 输出画框固定为规格像素尺寸，图片在框内缩放/平移并保证始终覆盖画框；
//! 智能对齐按蒙版头顶位置与头宽推算缩放与位移，使头部占比一次到位。

use image::RgbaImage;

use crate::edit::Mask;
use crate::specs::Spec;

/// 画框内的图片变换（输出坐标 = 源坐标 × scale + t）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
}

/// 蒙版分析结果（与网页版 `analyzeMask` 同义）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskAnalysis {
    /// 头顶像素行（工作图坐标）。
    pub top: f32,
    /// 头宽（工作图坐标）。
    pub head_w: f32,
    /// 前景水平质心（工作图坐标）。
    pub center_x: f32,
}

/// 倾斜校正坐标映射：工作图坐标 → 倾斜后坐标（绕工作图中心旋转）。
pub fn tilt_point(x: f32, y: f32, work_w: f32, work_h: f32, tilt_deg: f32) -> (f32, f32) {
    if tilt_deg.abs() < 1e-4 {
        return (x, y);
    }
    let t = tilt_deg.to_radians();
    let (cx, cy) = (work_w / 2.0, work_h / 2.0);
    let (cos, sin) = (t.cos(), t.sin());
    let (dx, dy) = (x - cx, y - cy);
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

/// 最小缩放：倾斜后能水平/垂直铺满画框（内接矩形），保证任意平移都不露底色。
pub fn min_scale(work_w: f32, work_h: f32, out_w: f32, out_h: f32, tilt_deg: f32) -> f32 {
    let rot = tilt_deg.to_radians().abs();
    let (mut w, mut h) = (work_w, work_h);
    if rot > 1e-4 {
        let (cos, sin) = (rot.cos(), rot.sin());
        w = (w * cos - h * sin).max(1.0);
        h = (h * cos - w * sin).max(1.0);
    }
    (out_w / w).max(out_h / h)
}

/// 约束变换：缩放限制在 `[min, min×6]`，位移不露出画框外空白。
pub fn clamp(tf: &mut Transform, work_w: f32, work_h: f32, out_w: f32, out_h: f32, tilt_deg: f32) {
    let ms = min_scale(work_w, work_h, out_w, out_h, tilt_deg);
    tf.scale = tf.scale.clamp(ms, ms * 6.0);
    let dw = work_w * tf.scale;
    let dh = work_h * tf.scale;
    tf.tx = tf.tx.min(0.0).max(out_w - dw);
    tf.ty = tf.ty.min(0.0).max(out_h - dh);
}

/// 适配居中：按覆盖画框 1.08 倍缩放并居中（无蒙版分析时的兜底）。
pub fn fit_center(work_w: f32, work_h: f32, out_w: f32, out_h: f32, tilt_deg: f32) -> Transform {
    let mut scale = (out_w / work_w).max(out_h / work_h) * 1.08;
    scale = scale.max(min_scale(work_w, work_h, out_w, out_h, tilt_deg) * 1.08);
    let mut tf = Transform {
        scale,
        tx: (out_w - work_w * scale) / 2.0,
        ty: (out_h - work_h * scale) / 2.0,
    };
    clamp(&mut tf, work_w, work_h, out_w, out_h, tilt_deg);
    tf
}

/// 分析蒙版：头顶行、头宽（头顶下 25% 行宽的 40 分位数）、水平质心。
///
/// 为加速，按宽度降到 200 列后统计（与网页版一致）。
pub fn analyze_mask(mask: &Mask) -> Option<MaskAnalysis> {
    let aw = 200u32.min(mask.w.max(1));
    let ah = ((mask.h as f32 * (aw as f32 / mask.w as f32)).round() as u32).max(1);
    let sx = mask.w as f32 / aw as f32;
    let sy = mask.h as f32 / ah as f32;
    let fg = |x: u32, y: u32| mask.get((x as f32 * sx) as i32, (y as f32 * sy) as i32) >= 128;

    let mut rows: Vec<(u32, i32, i32, u64)> = Vec::with_capacity(ah as usize);
    for y in 0..ah {
        let (mut count, mut minx, mut maxx, mut sum) = (0u32, -1i32, -1i32, 0u64);
        for x in 0..aw {
            if fg(x, y) {
                count += 1;
                sum += x as u64;
                if minx < 0 {
                    minx = x as i32;
                }
                maxx = x as i32;
            }
        }
        rows.push((count, minx, maxx, sum));
    }
    let threshold = aw as f32 * 0.02;
    let top = rows.iter().position(|r| r.0 as f32 > threshold)?;
    let bottom = rows.iter().rposition(|r| r.0 as f32 > threshold)?;
    if bottom <= top {
        return None;
    }

    // 头宽：头顶往下 25% 区域内行宽的 40 分位数（抵抗蓬松头发干扰）
    let head_end = (top + ((bottom - top) as f32 * 0.25).round() as usize).min(bottom);
    let mut widths: Vec<i32> = (top..=head_end)
        .filter(|&y| rows[y].0 as f32 > threshold)
        .map(|y| rows[y].2 - rows[y].1 + 1)
        .collect();
    if widths.is_empty() {
        return None;
    }
    widths.sort_unstable();
    let head_w = widths[(widths.len() as f32 * 0.4) as usize] as f32;

    // 水平中心：整体前景质心（身体居中比头部质心更稳）
    let mut tot = 0u64;
    let mut sum = 0u64;
    for r in &rows {
        tot += r.0 as u64;
        sum += r.3;
    }
    let cx = if tot > 0 {
        sum as f32 / tot as f32
    } else {
        aw as f32 / 2.0
    };

    Some(MaskAnalysis {
        top: top as f32 * sy,
        head_w: head_w * sx,
        center_x: cx * sx,
    })
}

/// 智能对齐：按规格头顶/下巴参考线计算缩放与位移。
pub fn auto_align(
    mask: &Mask,
    work_w: f32,
    work_h: f32,
    out_w: f32,
    out_h: f32,
    spec: &Spec,
    tilt_deg: f32,
) -> Transform {
    let Some(a) = analyze_mask(mask) else {
        return fit_center(work_w, work_h, out_w, out_h, tilt_deg);
    };
    if a.head_w < 4.0 {
        return fit_center(work_w, work_h, out_w, out_h, tilt_deg);
    }
    let target_top = spec.head.top * out_h;
    let target_chin = spec.head.chin * out_h;
    // 头高 ≈ 头宽 × 1.45（含发型的统计平均）
    let head_px = a.head_w * 1.45;
    let ms = min_scale(work_w, work_h, out_w, out_h, tilt_deg);
    let scale = ((target_chin - target_top) / head_px).clamp(ms, ms * 6.0);
    let (hx, hy) = tilt_point(a.center_x, a.top, work_w, work_h, tilt_deg);
    let mut tf = Transform {
        scale,
        tx: out_w / 2.0 - hx * scale,
        ty: target_top - hy * scale,
    };
    clamp(&mut tf, work_w, work_h, out_w, out_h, tilt_deg);
    tf
}

/// 缩放滑块的百分比（100–500），与网页版同步逻辑一致。
pub fn zoom_percent(scale: f32, work_w: f32, work_h: f32, out_w: f32, out_h: f32) -> u32 {
    let ms = (out_w / work_w).max(out_h / work_h);
    ((scale / ms) * 100.0).round().clamp(100.0, 500.0) as u32
}

/// 以画框中心为锚点缩放到指定百分比（100–500）。
pub fn zoom_to(
    tf: &mut Transform,
    percent: u32,
    work_w: f32,
    work_h: f32,
    out_w: f32,
    out_h: f32,
    tilt_deg: f32,
) {
    let ms = (out_w / work_w).max(out_h / work_h);
    let target = ms * percent.max(1) as f32 / 100.0;
    let factor = target / tf.scale.max(1e-6);
    zoom_at(
        tf,
        out_w / 2.0,
        out_h / 2.0,
        factor,
        work_w,
        work_h,
        out_w,
        out_h,
        tilt_deg,
    );
}

/// 以 `(px, py)` 为锚点缩放。
#[allow(clippy::too_many_arguments)]
pub fn zoom_at(
    tf: &mut Transform,
    px: f32,
    py: f32,
    factor: f32,
    work_w: f32,
    work_h: f32,
    out_w: f32,
    out_h: f32,
    tilt_deg: f32,
) {
    tf.tx = px - factor * (px - tf.tx);
    tf.ty = py - factor * (py - tf.ty);
    tf.scale *= factor;
    clamp(tf, work_w, work_h, out_w, out_h, tilt_deg);
}

/// 按变换渲染裁剪结果（双线性采样）。
pub fn render(src: &RgbaImage, tf: &Transform, out_w: u32, out_h: u32) -> RgbaImage {
    let mut out = RgbaImage::new(out_w.max(1), out_h.max(1));
    let inv = 1.0 / tf.scale.max(1e-6);
    let sw = src.width() as f32;
    let sh = src.height() as f32;
    for y in 0..out.height() {
        for x in 0..out.width() {
            let sx = (x as f32 + 0.5 - tf.tx) * inv - 0.5;
            let sy = (y as f32 + 0.5 - tf.ty) * inv - 0.5;
            let px = if sx < 0.0 || sy < 0.0 || sx > sw - 1.0 || sy > sh - 1.0 {
                [255, 255, 255, 255]
            } else {
                sample_bilinear(src, sx, sy)
            };
            out.put_pixel(x, y, image::Rgba(px));
        }
    }
    out
}

fn sample_bilinear(src: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(src.width() - 1);
    let y1 = (y0 + 1).min(src.height() - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let mut out = [0u8; 4];
    for (c, slot) in out.iter_mut().enumerate() {
        let p00 = src.get_pixel(x0, y0)[c] as f32;
        let p10 = src.get_pixel(x1, y0)[c] as f32;
        let p01 = src.get_pixel(x0, y1)[c] as f32;
        let p11 = src.get_pixel(x1, y1)[c] as f32;
        let top = p00 * (1.0 - fx) + p10 * fx;
        let bottom = p01 * (1.0 - fx) + p11 * fx;
        *slot = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specs;

    #[test]
    fn 最小缩放保证覆盖画框() {
        let ms = min_scale(400.0, 300.0, 295.0, 413.0, 0.0);
        assert!((ms - 413.0 / 300.0).abs() < 1e-4);
    }

    #[test]
    fn 倾斜后最小缩放更大() {
        let flat = min_scale(400.0, 300.0, 295.0, 413.0, 0.0);
        let tilted = min_scale(400.0, 300.0, 295.0, 413.0, 10.0);
        assert!(tilted >= flat);
    }

    #[test]
    fn 适配居中不露白() {
        let tf = fit_center(400.0, 300.0, 295.0, 413.0, 0.0);
        assert!(tf.tx <= 0.0 && tf.ty <= 0.0);
        assert!(tf.tx + 400.0 * tf.scale >= 295.0 - 1e-3);
        assert!(tf.ty + 300.0 * tf.scale >= 413.0 - 1e-3);
    }

    #[test]
    fn 蒙版分析定位头顶与头宽() {
        let mut m = Mask::new(400, 600);
        // 头部：y 60–160，宽 100 居中；身体：y 160–600，宽 240 居中
        for y in 60..160 {
            for x in 150..250 {
                m.data[y * 400 + x] = 255;
            }
        }
        for y in 160..600 {
            for x in 80..320 {
                m.data[y * 400 + x] = 255;
            }
        }
        let a = analyze_mask(&m).unwrap();
        assert!((a.top - 60.0).abs() <= 5.0, "top={}", a.top);
        assert!((a.head_w - 100.0).abs() <= 6.0, "head_w={}", a.head_w);
        assert!((a.center_x - 200.0).abs() <= 4.0, "cx={}", a.center_x);
    }

    #[test]
    fn 空蒙版回退适配居中() {
        let m = Mask::new(100, 100);
        let tf = auto_align(&m, 100.0, 100.0, 295.0, 413.0, specs::by_id("1inch"), 0.0);
        let fit = fit_center(100.0, 100.0, 295.0, 413.0, 0.0);
        assert!((tf.scale - fit.scale).abs() < 1e-4);
    }

    #[test]
    fn 自动对齐后头部落在参考线附近() {
        let mut m = Mask::new(400, 600);
        for y in 60..160 {
            for x in 150..250 {
                m.data[y * 400 + x] = 255;
            }
        }
        for y in 160..600 {
            for x in 80..320 {
                m.data[y * 400 + x] = 255;
            }
        }
        let spec = specs::by_id("1inch");
        let tf = auto_align(
            &m,
            400.0,
            600.0,
            spec.px_w as f32,
            spec.px_h as f32,
            spec,
            0.0,
        );
        let top_out = tf.ty + 60.0 * tf.scale;
        let target = spec.head.top * spec.px_h as f32;
        assert!(
            (top_out - target).abs() < 40.0,
            "top={top_out} target={target}"
        );
    }

    #[test]
    fn 缩放百分比保持一百到五百() {
        let ms = min_scale(400.0, 300.0, 295.0, 413.0, 0.0);
        let mut tf = Transform {
            scale: ms,
            tx: 0.0,
            ty: 0.0,
        };
        assert_eq!(zoom_percent(tf.scale, 400.0, 300.0, 295.0, 413.0), 100);
        zoom_to(&mut tf, 300, 400.0, 300.0, 295.0, 413.0, 0.0);
        assert!((zoom_percent(tf.scale, 400.0, 300.0, 295.0, 413.0) as i32 - 300).abs() <= 1);
    }

    #[test]
    fn 渲染输出尺寸与覆盖() {
        let src = RgbaImage::from_pixel(100, 100, image::Rgba([10, 20, 30, 255]));
        let tf = fit_center(100.0, 100.0, 295.0, 413.0, 0.0);
        let out = render(&src, &tf, 295, 413);
        assert_eq!(out.dimensions(), (295, 413));
        assert_eq!(out.get_pixel(10, 10).0, [10, 20, 30, 255]);
    }
}
