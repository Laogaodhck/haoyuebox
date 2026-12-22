//! 批量去水印。
//!
//! 选区可用归一化矩形（框选，可多块）或灰度蒙版（涂抹），按比例应用到
//! 每张图片；四种处理方式：模糊 / 像素化 / 纯色覆盖 / 周边取色。

use image::RgbaImage;

/// 归一化矩形（0–1，相对图片宽高）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl NormRect {
    /// 由拖拽起止点生成（先钳制再取 min/abs，保证不越界）。
    pub fn from_drag(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        let cl = |v: f32| v.clamp(0.0, 1.0);
        let (x0, y0, x1, y1) = (cl(x0), cl(y0), cl(x1), cl(y1));
        Self {
            x: x0.min(x1),
            y: y0.min(y1),
            w: (x1 - x0).abs(),
            h: (y1 - y0).abs(),
        }
    }

    /// 换算成像素矩形，并钳制在画布内。
    pub fn to_px(&self, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
        let x = (self.x * w as f32).round().max(0.0) as u32;
        let y = (self.y * h as f32).round().max(0.0) as u32;
        let rw = (self.w * w as f32).round() as u32;
        let rh = (self.h * h as f32).round() as u32;
        if rw == 0 || rh == 0 || x >= w || y >= h {
            return None;
        }
        Some((x, y, rw.min(w - x), rh.min(h - y)))
    }
}

/// 涂抹笔画：归一化坐标（0–1），`size` 为笔刷半径占短边的比例。
///
/// 按比例存储，重放到任意尺寸的图片上都能得到同一位置的蒙版。
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub erase: bool,
    pub size: f32,
    pub points: Vec<(f32, f32)>,
}

impl Stroke {
    pub fn new(erase: bool, size: f32) -> Self {
        Self {
            erase,
            size: size.clamp(0.001, 0.5),
            points: Vec::new(),
        }
    }

    /// 追加一个归一化点（同点重复会被跳过，避免无意义重复绘制）。
    pub fn push(&mut self, x: f32, y: f32) {
        let p = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        if let Some(last) = self.points.last() {
            if (last.0 - p.0).abs() < 1e-4 && (last.1 - p.1).abs() < 1e-4 {
                return;
            }
        }
        self.points.push(p);
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// 把笔画重放成灰度蒙版（255 = 处理）。擦除笔画按顺序清 0。
pub fn rasterize_mask(w: u32, h: u32, strokes: &[Stroke]) -> Vec<u8> {
    let mut mask = vec![0u8; (w * h) as usize];
    if w == 0 || h == 0 {
        return mask;
    }
    let (sw, sh) = (w as f32, h as f32);
    let minor = sw.min(sh);
    for s in strokes {
        if s.points.is_empty() {
            continue;
        }
        let r = (s.size * minor).max(0.8);
        let val = if s.erase { 0 } else { 255 };
        let pts: Vec<(f32, f32)> = s.points.iter().map(|(x, y)| (x * sw, y * sh)).collect();
        if pts.len() == 1 {
            stamp_capsule(&mut mask, w, h, pts[0], pts[0], r, val);
            continue;
        }
        for pair in pts.windows(2) {
            stamp_capsule(&mut mask, w, h, pair[0], pair[1], r, val);
        }
    }
    mask
}

/// 在蒙版上画一段带圆头的线段（半径 r）。
fn stamp_capsule(mask: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), r: f32, val: u8) {
    let x0 = ((a.0.min(b.0) - r).floor().max(0.0)) as u32;
    let y0 = ((a.1.min(b.1) - r).floor().max(0.0)) as u32;
    let x1 = ((a.0.max(b.0) + r).ceil().min(w as f32 - 1.0)) as u32;
    let y1 = ((a.1.max(b.1) + r).ceil().min(h as f32 - 1.0)) as u32;
    if x1 < x0 || y1 < y0 {
        return;
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let r2 = r * r;
    for y in y0..=y1 {
        let row = (y * w) as usize;
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // 点到线段最近距离的平方
            let t = if len2 <= f32::EPSILON {
                0.0
            } else {
                (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0)
            };
            let (cx, cy) = (a.0 + dx * t, a.1 + dy * t);
            let d2 = (px - cx) * (px - cx) + (py - cy) * (py - cy);
            if d2 <= r2 {
                mask[row + x as usize] = val;
            }
        }
    }
}

/// 处理方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 高斯/盒式模糊，强度越大越糊。
    Blur,
    /// 像素化（马赛克）。
    Block,
    /// 纯色覆盖。
    Fill,
    /// 周边取色（中位数）覆盖。
    Median,
}

impl Mode {
    pub fn labels() -> &'static [&'static str] {
        &["模糊", "马赛克", "纯色覆盖", "周边取色"]
    }
    pub fn from_index(i: usize) -> Mode {
        match i {
            1 => Mode::Block,
            2 => Mode::Fill,
            3 => Mode::Median,
            _ => Mode::Blur,
        }
    }
}

/// 对整幅图应用去水印。
///
/// - `rects`：归一化矩形选区（可多块）；
/// - `mask`：可选涂抹蒙版（255 = 处理），与图片同尺寸；
/// - `strength`：1–10；
/// - `color`：纯色覆盖用的颜色。
pub fn apply(
    img: &mut RgbaImage,
    rects: &[NormRect],
    mask: Option<&[u8]>,
    mode: Mode,
    strength: u8,
    color: [u8; 3],
) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let strength = strength.clamp(1, 10) as f32;

    // 选择位图：1 = 处理（矩形内或蒙版内）
    let mut sel = vec![0u8; (w * h) as usize];
    for rect in rects {
        if let Some((x, y, rw, rh)) = rect.to_px(w, h) {
            for yy in y..y + rh {
                let row = (yy * w) as usize;
                for xx in x..x + rw {
                    sel[row + xx as usize] = 255;
                }
            }
        }
    }
    if let Some(m) = mask {
        if m.len() == sel.len() {
            for (s, a) in sel.iter_mut().zip(m.iter()) {
                *s = (*s).max(*a);
            }
        }
    }
    if sel.iter().all(|v| *v == 0) {
        return;
    }

    match mode {
        Mode::Blur => {
            // 半径随选区大小与强度变化，与网页版同一公式；仅有涂抹蒙版时按短边估算
            let min_side = rects
                .iter()
                .filter_map(|r| r.to_px(w, h))
                .map(|(_, _, rw, rh)| rw.min(rh))
                .min()
                .unwrap_or(0);
            let radius = if min_side > 0 {
                ((min_side as f32 * (strength / 10.0) * 0.5).round() as usize).max(2)
            } else {
                ((w.min(h) as f32 * (strength / 10.0) * 0.04).round() as usize).max(2)
            };
            let blurred = box_blur_rgba(img, radius);
            blend(img, &blurred, &sel);
        }
        Mode::Block => {
            let factor = ((40.0 - strength * 3.5).round() as u32).max(4);
            let blocked = pixelate(img, factor, &sel);
            blend(img, &blocked, &sel);
        }
        Mode::Fill => {
            for (i, a) in sel.iter().enumerate() {
                if *a == 0 {
                    continue;
                }
                let t = *a as f32 / 255.0;
                let px = img.get_pixel_mut((i as u32) % w, (i as u32) / w);
                for c in 0..3 {
                    let src = color[c] as f32;
                    px[c] = (px[c] as f32 * (1.0 - t) + src * t).round() as u8;
                }
            }
        }
        Mode::Median => {
            let ring_color = ring_median(img, &sel);
            apply_fill(img, &sel, ring_color);
        }
    }
}

fn apply_fill(img: &mut RgbaImage, sel: &[u8], color: [u8; 3]) {
    let w = img.width();
    for (i, a) in sel.iter().enumerate() {
        if *a == 0 {
            continue;
        }
        let t = *a as f32 / 255.0;
        let px = img.get_pixel_mut((i as u32) % w, (i as u32) / w);
        for c in 0..3 {
            px[c] = (px[c] as f32 * (1.0 - t) + color[c] as f32 * t).round() as u8;
        }
    }
}

/// 按选择掩码把处理后图像混合回原图（支持蒙版软边）。
fn blend(img: &mut RgbaImage, processed: &RgbaImage, sel: &[u8]) {
    let w = img.width();
    for (i, a) in sel.iter().enumerate() {
        if *a == 0 {
            continue;
        }
        let t = *a as f32 / 255.0;
        let (x, y) = ((i as u32) % w, (i as u32) / w);
        let src = *processed.get_pixel(x, y);
        let px = img.get_pixel_mut(x, y);
        for c in 0..3 {
            px[c] = (px[c] as f32 * (1.0 - t) + src[c] as f32 * t).round() as u8;
        }
    }
}

/// 可分离盒式模糊（RGBA），等价于网页版 `filter: blur()` 的近似。
pub fn box_blur_rgba(img: &RgbaImage, radius: usize) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let r = radius.max(1);
    let src = img.as_raw();
    let mut tmp = vec![0u8; w * h * 4];
    let mut out = vec![0u8; w * h * 4];
    // 横向
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(w);
            for c in 0..4 {
                let mut sum = 0u32;
                for xx in x0..x1 {
                    sum += src[(y * w + xx) * 4 + c] as u32;
                }
                tmp[(y * w + x) * 4 + c] = (sum / (x1 - x0) as u32) as u8;
            }
        }
    }
    // 纵向
    for y in 0..h {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(h);
        for x in 0..w {
            for c in 0..4 {
                let mut sum = 0u32;
                for yy in y0..y1 {
                    sum += tmp[(yy * w + x) * 4 + c] as u32;
                }
                out[(y * w + x) * 4 + c] = (sum / (y1 - y0) as u32) as u8;
            }
        }
    }
    RgbaImage::from_raw(img.width(), img.height(), out).expect("尺寸一致")
}

/// 像素化：按 `factor` 分块取块内均值再铺满，仅对选区生效（选区外保持原样）。
#[allow(clippy::manual_checked_ops)]
fn pixelate(img: &RgbaImage, factor: u32, sel: &[u8]) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let bw = factor.min(w - x);
            let bh = factor.min(h - y);
            let mut sums = [0u64; 4];
            let mut count = 0u64;
            for yy in y..y + bh {
                for xx in x..x + bw {
                    let i = (yy * w + xx) as usize;
                    if sel[i] == 0 {
                        continue;
                    }
                    let px = img.get_pixel(xx, yy);
                    for c in 0..4 {
                        sums[c] += px[c] as u64;
                    }
                    count += 1;
                }
            }
            if count > 0 {
                let avg = [
                    (sums[0] / count) as u8,
                    (sums[1] / count) as u8,
                    (sums[2] / count) as u8,
                    (sums[3] / count) as u8,
                ];
                for yy in y..y + bh {
                    for xx in x..x + bw {
                        let i = (yy * w + xx) as usize;
                        if sel[i] > 0 {
                            out.put_pixel(xx, yy, image::Rgba(avg));
                        }
                    }
                }
            }
            x += factor;
        }
        y += factor;
    }
    out
}

/// 采集选区外围一圈像素的中位数颜色（周边取色）。
fn ring_median(img: &RgbaImage, sel: &[u8]) -> [u8; 3] {
    let (w, h) = img.dimensions();
    let ring = (w.min(h) as f32 * 0.04).max(4.0) as i32;
    let step = (w.min(h) / 200).max(1) as i32;
    let mut colors: Vec<[u8; 3]> = Vec::new();
    // 选区边界：从选区内像素向外探测第一个选区外像素
    for (i, a) in sel.iter().enumerate() {
        if *a == 0 {
            continue;
        }
        let x = (i as u32 % w) as i32;
        let y = (i as u32 / w) as i32;
        if x % step != 0 || y % step != 0 {
            continue;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let px = x + dx * ring;
            let py = y + dy * ring;
            if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                continue;
            }
            if sel[py as usize * w as usize + px as usize] > 128 {
                continue;
            }
            let c = img.get_pixel(px as u32, py as u32);
            colors.push([c[0], c[1], c[2]]);
            break;
        }
    }
    if colors.is_empty() {
        return [255, 255, 255];
    }
    let mut out = [0u8; 3];
    for c in 0..3 {
        let mut vals: Vec<u8> = colors.iter().map(|v| v[c]).collect();
        vals.sort_unstable();
        out[c] = vals[vals.len() / 2];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn 拖拽矩形归一化() {
        let r = NormRect::from_drag(0.8, 0.9, 0.2, 0.1);
        assert!((r.x - 0.2).abs() < 1e-6);
        assert!((r.w - 0.6).abs() < 1e-6);
        assert!((r.y - 0.1).abs() < 1e-6);
        assert!((r.h - 0.8).abs() < 1e-6);
    }

    #[test]
    fn 像素矩形钳制在画布内() {
        let r = NormRect {
            x: 0.9,
            y: 0.9,
            w: 0.5,
            h: 0.5,
        };
        let (x, y, w, h) = r.to_px(100, 100).unwrap();
        assert_eq!((x, y), (90, 90));
        assert_eq!((w, h), (10, 10));
        assert!(NormRect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.2
        }
        .to_px(10, 10)
        .is_none());
    }

    #[test]
    fn 纯色覆盖只改选区() {
        let mut img = RgbaImage::from_pixel(20, 20, Rgba([10, 20, 30, 255]));
        let rect = NormRect {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 0.5,
        };
        apply(&mut img, &[rect], None, Mode::Fill, 5, [255, 0, 0]);
        assert_eq!(img.get_pixel(1, 1).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(15, 15).0, [10, 20, 30, 255]);
    }

    #[test]
    fn 周边取色用背景色填充() {
        let mut img = RgbaImage::from_pixel(40, 40, Rgba([200, 200, 200, 255]));
        // 中间画一块深色“水印”
        for y in 15..25 {
            for x in 15..25 {
                img.put_pixel(x, y, Rgba([10, 10, 10, 255]));
            }
        }
        let rect = NormRect {
            x: 0.35,
            y: 0.35,
            w: 0.3,
            h: 0.3,
        };
        apply(&mut img, &[rect], None, Mode::Median, 5, [0, 0, 0]);
        let p = img.get_pixel(20, 20).0;
        assert!(p[0] > 150, "应填充为周边浅色，实际 {p:?}");
    }

    #[test]
    fn 马赛克不越界且改变选区() {
        let mut img = RgbaImage::new(40, 40);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = Rgba([(x * 6) as u8, (y * 6) as u8, 50, 255]);
        }
        let before = img.get_pixel(11, 11).0;
        apply(
            &mut img,
            &[NormRect {
                x: 0.1,
                y: 0.1,
                w: 0.6,
                h: 0.6,
            }],
            None,
            Mode::Block,
            8,
            [0, 0, 0],
        );
        assert_eq!(img.dimensions(), (40, 40));
        assert_ne!(img.get_pixel(11, 11).0, before);
        assert_eq!(img.get_pixel(39, 39).0, [234, 234, 50, 255]);
    }

    #[test]
    fn 蒙版软边按透明度混合() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 255]));
        let mask = vec![0u8, 128, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        apply(&mut img, &[], Some(&mask), Mode::Fill, 5, [255, 255, 255]);
        assert_eq!(img.get_pixel(1, 0).0[0], 128);
        assert_eq!(img.get_pixel(2, 0).0[0], 255);
        assert_eq!(img.get_pixel(0, 0).0[0], 0);
    }

    #[test]
    fn 空选区不改图() {
        let mut img = RgbaImage::from_pixel(8, 8, Rgba([1, 2, 3, 255]));
        let before = img.clone();
        apply(&mut img, &[], None, Mode::Blur, 5, [0, 0, 0]);
        assert_eq!(img, before);
    }

    #[test]
    fn 涂抹单点生成圆斑() {
        let mut s = Stroke::new(false, 0.1); // 半径 = 100 * 0.1 = 10px
        s.push(0.5, 0.5);
        let mask = rasterize_mask(100, 100, &[s]);
        assert_eq!(mask[50 * 100 + 50], 255, "中心应被涂抹");
        assert_eq!(mask[5 * 100 + 5], 0, "远角应保持 0");
        // 半径 10：距中心 9px 在内，11px 在外
        assert_eq!(mask[50 * 100 + 59], 255);
        assert_eq!(mask[50 * 100 + 62], 0);
    }

    #[test]
    fn 涂抹两点连成直线() {
        let mut s = Stroke::new(false, 0.05);
        s.push(0.1, 0.5);
        s.push(0.9, 0.5);
        let mask = rasterize_mask(100, 100, &[s]);
        assert_eq!(mask[50 * 100 + 50], 255, "中间点应被连线覆盖");
        assert_eq!(mask[10 * 100 + 50], 0, "远离笔画处为 0");
    }

    #[test]
    fn 擦除笔画清空已有蒙版() {
        let mut paint = Stroke::new(false, 0.2);
        paint.push(0.5, 0.5);
        let mut erase = Stroke::new(true, 0.2);
        erase.push(0.5, 0.5);
        let mask = rasterize_mask(100, 100, &[paint, erase]);
        assert_eq!(mask[50 * 100 + 50], 0, "后画的擦除应清掉涂抹");
    }

    #[test]
    fn 涂抹蒙版参与去水印() {
        let mut img = RgbaImage::from_pixel(60, 60, Rgba([0, 0, 0, 255]));
        let mut s = Stroke::new(false, 0.2);
        s.push(0.5, 0.5);
        let mask = rasterize_mask(60, 60, &[s]);
        apply(&mut img, &[], Some(&mask), Mode::Fill, 5, [255, 255, 255]);
        assert_eq!(img.get_pixel(30, 30).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(1, 1).0, [0, 0, 0, 255]);
    }
}
