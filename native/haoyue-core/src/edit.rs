//! 蒙版编辑与合成。
//!
//! - [`Mask`]：单通道人像蒙版，支持笔刷涂擦与撤销快照；
//! - [`composite`]：蒙版 × 工作图 → 指定底色成品图，可选人像倾斜校正；
//! - [`compose_images`]：多图拼接（复用 [`crate::compose`] 的布局结果）。

use image::{imageops, GrayImage, RgbaImage};

use crate::compose::{self, Dim, Mode};

/// 人像蒙版（`0` = 背景，`255` = 人像）。
#[derive(Clone, PartialEq, Eq)]
pub struct Mask {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

impl Mask {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            data: vec![0; (w * h) as usize],
        }
    }

    pub fn from_gray(g: &GrayImage) -> Self {
        let (w, h) = g.dimensions();
        Self {
            w,
            h,
            data: g.as_raw().clone(),
        }
    }

    pub fn to_gray(&self) -> GrayImage {
        GrayImage::from_raw(self.w, self.h, self.data.clone()).expect("蒙版尺寸一致")
    }

    /// 取蒙版值，越界按 0 处理。
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return 0;
        }
        self.data[y as usize * self.w as usize + x as usize]
    }

    /// 一笔：在线段 `(x0,y0)-(x1,y1)` 上以 `radius` 半径压入 `value`（软边）。
    pub fn stroke(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, value: u8) {
        let r = radius.max(1.0);
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let steps = (len / (r * 0.35).max(1.0)).ceil().max(1.0) as usize;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            self.stamp(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, r, value);
        }
    }

    fn stamp(&mut self, cx: f32, cy: f32, r: f32, value: u8) {
        let x0 = (cx - r).floor() as i32;
        let x1 = (cx + r).ceil() as i32;
        let y0 = (cy - r).floor() as i32;
        let y1 = (cy + r).ceil() as i32;
        // 软边：从 1.0 到 0.0 线性衰减，避免笔触硬边
        let inner = r * 0.65;
        for y in y0..=y1 {
            for x in x0..=x1 {
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                if d > r {
                    continue;
                }
                let w = if d <= inner {
                    1.0
                } else {
                    (r - d) / (r - inner).max(1e-3)
                };
                let idx = y as usize * self.w as usize + x as usize;
                let cur = self.data[idx] as f32;
                self.data[idx] = (cur + (value as f32 - cur) * w).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// 撤销栈：按总字节预算限制层数（对应网页版 16MB 预算）。
pub struct UndoStack {
    snaps: std::collections::VecDeque<Vec<u8>>,
    budget: usize,
}

impl Default for UndoStack {
    fn default() -> Self {
        Self {
            snaps: std::collections::VecDeque::new(),
            budget: 16 * 1024 * 1024,
        }
    }
}

impl UndoStack {
    pub fn clear(&mut self) {
        self.snaps.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.snaps.is_empty()
    }

    /// 入栈一份蒙版快照，超出预算时丢弃最旧的一层。
    pub fn push(&mut self, mask: &Mask) {
        let px = mask.data.len().max(1);
        let max_layers = (self.budget / px).clamp(3, 12);
        self.snaps.push_back(mask.data.clone());
        while self.snaps.len() > max_layers {
            self.snaps.pop_front();
        }
    }

    /// 出栈恢复；无快照时返回 `false`。
    pub fn undo(&mut self, mask: &mut Mask) -> bool {
        match self.snaps.pop_back() {
            Some(snap) if snap.len() == mask.data.len() => {
                mask.data = snap;
                true
            }
            _ => false,
        }
    }
}

/// 蒙版合成：以 `bg` 为底色输出成品图；`tilt_deg` 绕工作图中心旋转人像。
pub fn composite(img: &RgbaImage, mask: &Mask, bg: [u8; 3], tilt_deg: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([bg[0], bg[1], bg[2], 255]));
    let rad = tilt_deg.to_radians();
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (cos, sin) = (rad.cos(), rad.sin());
    for y in 0..h {
        for x in 0..w {
            // 反向旋转采样：输出坐标 → 工作图坐标
            let (sx, sy) = if rad.abs() < 1e-4 {
                (x as f32, y as f32)
            } else {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                (
                    cx + dx * cos + dy * sin - 0.5,
                    cy - dx * sin + dy * cos - 0.5,
                )
            };
            let a = sample_mask(mask, sx, sy);
            if a == 0 {
                continue;
            }
            let px = sample_rgba(img, sx, sy);
            let alpha = a as f32 / 255.0;
            let dst = out.get_pixel_mut(x, y);
            for c in 0..3 {
                let v = px[c] as f32 * alpha + bg[c] as f32 * (1.0 - alpha);
                dst[c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn sample_mask(mask: &Mask, x: f32, y: f32) -> u8 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let (x0, y0) = (x0 as i32, y0 as i32);
    let p = |dx: i32, dy: i32| mask.get(x0 + dx, y0 + dy) as f32;
    let top = p(0, 0) * (1.0 - fx) + p(1, 0) * fx;
    let bottom = p(0, 1) * (1.0 - fx) + p(1, 1) * fx;
    (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8
}

fn sample_rgba(img: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let x = x.clamp(0.0, img.width().saturating_sub(1) as f32);
    let y = y.clamp(0.0, img.height().saturating_sub(1) as f32);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(img.width() - 1);
    let y1 = (y0 + 1).min(img.height() - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let mut out = [0u8; 4];
    for (c, slot) in out.iter_mut().enumerate() {
        let p00 = img.get_pixel(x0, y0)[c] as f32;
        let p10 = img.get_pixel(x1, y0)[c] as f32;
        let p01 = img.get_pixel(x0, y1)[c] as f32;
        let p11 = img.get_pixel(x1, y1)[c] as f32;
        let top = p00 * (1.0 - fx) + p10 * fx;
        let bottom = p01 * (1.0 - fx) + p11 * fx;
        *slot = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// 多图合成（拼接 / 网格），背景为 `bg`，返回成品图。
pub fn compose_images(
    images: &[RgbaImage],
    mode: Mode,
    cols: Option<u32>,
    gap: u32,
    bg: [u8; 3],
) -> Option<RgbaImage> {
    let dims: Vec<Dim> = images
        .iter()
        .map(|i| Dim {
            w: i.width(),
            h: i.height(),
        })
        .collect();
    let plan = compose::compute_layout(&dims, mode, cols, gap)?;
    let mut out = RgbaImage::from_pixel(
        plan.width.max(1),
        plan.height.max(1),
        image::Rgba([bg[0], bg[1], bg[2], 255]),
    );
    for (img, b) in images.iter().zip(plan.boxes.iter()) {
        let scaled;
        let src: &RgbaImage = if (b.w, b.h) == (img.width(), img.height()) {
            img
        } else {
            scaled = imageops::resize(
                img,
                b.w.max(1),
                b.h.max(1),
                imageops::FilterType::CatmullRom,
            );
            &scaled
        };
        imageops::overlay(&mut out, src, b.x as i64, b.y as i64);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn 笔刷涂实与擦除() {
        let mut m = Mask::new(20, 20);
        m.stroke(10.0, 10.0, 10.0, 10.0, 5.0, 255);
        assert_eq!(m.get(10, 10), 255);
        assert_eq!(m.get(0, 0), 0);
        m.stroke(10.0, 10.0, 10.0, 10.0, 5.0, 0);
        assert!(m.get(10, 10) < 40);
    }

    #[test]
    fn 越界取样返回零() {
        let m = Mask::new(4, 4);
        assert_eq!(m.get(-1, 2), 0);
        assert_eq!(m.get(4, 2), 0);
    }

    #[test]
    fn 合成后蒙版外为底色() {
        let img = RgbaImage::from_pixel(4, 4, Rgba([200, 100, 50, 255]));
        let mut m = Mask::new(4, 4);
        let out = composite(&img, &m, [10, 20, 30], 0.0);
        assert_eq!(out.get_pixel(1, 1).0, [10, 20, 30, 255]);

        m.stroke(2.0, 2.0, 2.0, 2.0, 1.0, 255);
        let out = composite(&img, &m, [10, 20, 30], 0.0);
        assert_eq!(out.get_pixel(2, 2).0, [200, 100, 50, 255]);
    }

    #[test]
    fn 撤销栈按预算限制层数() {
        let mut stack = UndoStack::default();
        let mut m = Mask::new(400, 400); // 160KB/层 → 预算 16MB 可存 100 层，上限 12
        stack.push(&m);
        for i in 0..40u8 {
            m.data[0] = i;
            stack.push(&m);
        }
        let mut cur = m.clone();
        cur.data[0] = 99;
        assert!(stack.undo(&mut cur));
        assert_eq!(cur.data[0], 39);
    }

    #[test]
    fn 合成拼接画布尺寸正确() {
        let a = RgbaImage::from_pixel(10, 20, Rgba([255, 0, 0, 255]));
        let b = RgbaImage::from_pixel(30, 10, Rgba([0, 255, 0, 255]));
        let out = compose_images(&[a, b], Mode::Horizontal, None, 5, [255, 255, 255]).unwrap();
        assert_eq!(out.dimensions(), (45, 20));
        assert_eq!(out.get_pixel(0, 5).0[0], 255); // 左图
        assert_eq!(out.get_pixel(40, 5).0[1], 255); // 右图
        assert_eq!(out.get_pixel(12, 2).0, [255, 255, 255, 255]); // 间隙为底色
    }
}
