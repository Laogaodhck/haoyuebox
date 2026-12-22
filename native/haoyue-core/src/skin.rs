//! 肤色检测与皮肤美白（对应 `js/segmenter.js` 的 `whitenData`）。
//!
//! 原版的皮肤置信度来自多分类模型第 2/3 通道；MODNet 只输出前景 alpha，
//! 因此这里用 YCbCr 肤色范围做平滑置信度估计，再与前景区相乘。
//! 美白公式与原版完全一致：白色 Screen 混合 × 置信度门控。

use image::RgbaImage;

/// 逐像素皮肤置信度（0–1），与图像同尺寸。
///
/// `alpha` 为前景蒙版（同尺寸），皮肤只可能出现在人像上；
/// 传 `None` 时按整幅图估计。
pub fn skin_confidence(img: &RgbaImage, alpha: Option<&[u8]>) -> Vec<f32> {
    let (w, h) = img.dimensions();
    let mut out = Vec::with_capacity((w * h) as usize);
    for (i, px) in img.pixels().enumerate() {
        let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        let cb = 128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b;
        let cr = 128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b;

        // 肤色区间用梯形隶属度，避免硬阈值造成美白边界
        let w_cb = trapezoid(cb, 16.0, 34.0, 110.0, 130.0);
        let w_cr = trapezoid(cr, 126.0, 136.0, 172.0, 186.0);
        // 极暗或极亮像素不算皮肤（黑发、高光）
        let w_y = trapezoid(y, 24.0, 40.0, 240.0, 250.0);
        // 通道关系：R 明显大于 G、B 才是肤色
        let w_rgb = if r > 60.0 && r > g && r > b && (r - g) > 8.0 {
            1.0
        } else {
            0.0
        };

        let mut conf = w_cb.min(w_cr).min(w_y) * w_rgb;
        if let Some(a) = alpha {
            conf *= a[i] as f32 / 255.0;
        }
        out.push(conf.clamp(0.0, 1.0));
    }
    out
}

/// 梯形隶属度：`[a, b]` 上升、`[b, c]` 为 1、`[c, d]` 下降。
fn trapezoid(v: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    if v <= a || v >= d {
        0.0
    } else if v < b {
        (v - a) / (b - a).max(1e-6)
    } else if v <= c {
        1.0
    } else {
        (d - v) / (d - c).max(1e-6)
    }
}

/// 皮肤美白：就地修改像素。`strength` 0–1（滑块 100 → 0.5 上限）。
///
/// screen(c) = 255 − (255−c)²/255：高光提亮多、暗部少，偏白不偏橙；
/// 强度再乘逐像素置信度，蒙版边缘自然羽化。返回实际处理的像素数。
pub fn whiten(img: &mut RgbaImage, skin: &[f32], strength: f32) -> usize {
    if strength <= 0.0 || skin.len() * 4 != img.as_raw().len() {
        return 0;
    }
    let mut n = 0;
    for (i, px) in img.pixels_mut().enumerate() {
        let a = skin[i];
        if a < 0.08 {
            continue; // 非皮肤像素零开销跳过
        }
        let t = strength * a;
        for c in 0..3 {
            let v = px[c] as f32;
            let screen = 255.0 - (255.0 - v) * (255.0 - v) / 255.0;
            px[c] = (v + (screen - v) * t).round().clamp(0.0, 255.0) as u8;
        }
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 肤色像素置信度高() {
        let mut img = RgbaImage::new(4, 4);
        for p in img.pixels_mut() {
            *p = image::Rgba([230, 190, 160, 255]);
        }
        let conf = skin_confidence(&img, None);
        assert!(conf.iter().all(|c| *c > 0.8), "conf={:?}", &conf[..4]);
    }

    #[test]
    fn 蓝色背景置信度为零() {
        let mut img = RgbaImage::new(4, 4);
        for p in img.pixels_mut() {
            *p = image::Rgba([20, 60, 200, 255]);
        }
        let conf = skin_confidence(&img, None);
        assert!(conf.iter().all(|c| *c < 0.05));
    }

    #[test]
    fn 蒙版外不美白() {
        let mut img = RgbaImage::new(2, 2);
        for p in img.pixels_mut() {
            *p = image::Rgba([200, 160, 140, 255]);
        }
        let alpha = vec![0u8, 255, 0, 255];
        let skin = skin_confidence(&img, Some(&alpha));
        assert_eq!(skin[0], 0.0);
        assert!(skin[1] > 0.0);
    }

    #[test]
    fn 美白提亮但不过曝() {
        let mut img = RgbaImage::new(1, 1);
        img.put_pixel(0, 0, image::Rgba([180, 150, 130, 255]));
        let skin = vec![1.0f32];
        let n = whiten(&mut img, &skin, 0.5);
        assert_eq!(n, 1);
        let p = img.get_pixel(0, 0);
        assert!(p[0] > 180 && p[0] < 255);
        assert!(p[1] > 150);
    }

    #[test]
    fn 零强度不改像素() {
        let mut img = RgbaImage::from_pixel(2, 2, image::Rgba([90, 80, 70, 255]));
        let before = img.clone();
        assert_eq!(whiten(&mut img, &vec![1.0; 4], 0.0), 0);
        assert_eq!(img, before);
    }
}
