//! 人像分割（对应 `js/segmenter.js`）。
//!
//! 原版用 MediaPipe WASM + `selfie_multiclass_256x256.tflite`；纯 Rust 侧
//! TFLite 前端不支持该模型的 `TRANSPOSE_CONV v3`，改用等价的 ONNX 人像抠图
//! 模型 `hivision_modnet.onnx`（MODNet 权重，约 24.7MB），由 tract 纯 Rust
//! 推理，无外部 DLL。
//!
//! 输入：1×3×H×W，float32，按 (x/255−0.5)/0.5 归一化（H/W 32 的倍数）。
//! 输出：1×1×H×W，alpha 蒙版（0–1），用于合成换底。
//!
//! 后处理流程与网页版一致（去掉多分类专属部分）：
//! 粗推理 → 导向滤波边缘吸附 → 滞后阈值二值化 → 3×3 中值去噪 →
//! 连通域清理 → 补洞 → 贴边补实 → 轮廓带连续 alpha。

use std::path::Path;
use std::time::Instant;

use image::{imageops, GrayImage, Luma, RgbaImage};
use tract_onnx::prelude::*;

/// 推理输入边长（MODNet 全卷积，长边固定 512）。
pub const INPUT_SIZE: usize = 512;

/// 工作图长边上限（控制内存与性能，与网页版一致）。
pub const MAX_DIM: u32 = 1600;

type Model = Box<dyn Runnable>;

/// 抠图结果：与人像同尺寸的 alpha 蒙版。
pub struct Matte {
    pub alpha: GrayImage,
    /// 推理耗时（毫秒），用于诊断日志。
    pub elapsed_ms: u128,
}

/// MODNet 会话：模型只加载一次，重复抠图复用。
pub struct Segmenter {
    plan: Model,
}

impl Segmenter {
    /// 装载 ONNX 模型（`.with_input_fact` 固定为 512×512 以跳过动态形状推导）。
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.is_file() {
            return Err(format!("找不到抠图模型：{}", path.display()));
        }
        let plan = tract_onnx::onnx()
            .model_for_path(path)
            .map_err(|e| format!("读取抠图模型失败：{e}"))?
            .with_input_fact(
                0,
                f32::fact([1, 3, INPUT_SIZE, INPUT_SIZE]).into(),
            )
            .map_err(|e| format!("抠图模型输入不匹配：{e}"))?
            .into_optimized()
            .map_err(|e| format!("优化抠图模型失败：{e}"))?
            .into_runnable()
            .map_err(|e| format!("加载抠图模型失败：{e}"))?;
        Ok(Self {
            plan: Box::new(plan),
        })
    }

    /// 对整幅照片做一次人像抠图（含后处理）。
    pub fn matte(&self, img: &RgbaImage) -> Result<Matte, String> {
        let started = Instant::now();
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return Err("图片为空".to_owned());
        }

        // 1) 缩放到模型输入并归一化到 [-1, 1]
        let small = imageops::resize(
            img,
            INPUT_SIZE as u32,
            INPUT_SIZE as u32,
            imageops::FilterType::Triangle,
        );
        let plane = INPUT_SIZE * INPUT_SIZE;
        let mut data = vec![0f32; 3 * plane];
        for (i, px) in small.pixels().enumerate() {
            for c in 0..3 {
                data[c * plane + i] = (px[c] as f32 / 255.0 - 0.5) / 0.5;
            }
        }
        let input = tract_ndarray::Array4::from_shape_vec((1, 3, INPUT_SIZE, INPUT_SIZE), data)
            .map_err(|e| format!("构造模型输入失败：{e}"))?;
        let outputs = self
            .plan
            .run(tvec!(input.into_tensor().into()))
            .map_err(|e| format!("抠图推理失败：{e}"))?;
        let view = outputs
            .first()
            .ok_or_else(|| "抠图模型没有输出".to_owned())?
            .to_plain_array_view::<f32>()
            .map_err(|e| format!("读取抠图输出失败：{e}"))?;
        let shape = view.shape().to_vec();
        if shape.len() < 2 {
            return Err("抠图输出维度异常".to_owned());
        }
        let (oh, ow) = (shape[shape.len() - 2], shape[shape.len() - 1]);
        let flat = view
            .as_slice()
            .ok_or_else(|| "抠图输出不是连续内存".to_owned())?;
        let start = flat.len().saturating_sub(oh * ow);
        let mut conf = resize_f32(&flat[start..], ow, oh, w as usize, h as usize);

        // 2) 导向滤波：以原图灰度为引导，把遮罩边缘吸附到真实发丝/衣缘
        let lum = luminance(img);
        let radius = ((w.min(h) as f32 * 0.01).round() as usize).max(6);
        let guided = guided_filter(&conf, &lum, w as usize, h as usize, radius, 8e-4);
        for (c, g) in conf.iter_mut().zip(guided.iter()) {
            *c = g * 0.75 + *c * 0.25;
        }

        // 3) 滞后阈值二值化 + 去噪 + 连通域清理 + 补洞
        let mut bin = hysteresis_bin(&conf, w as usize, h as usize, 0.5, 0.35);
        bin = median_filter3(&bin, w as usize, h as usize);
        solidify_borders(&mut bin, &conf, w as usize, h as usize);
        bin = clean_components(&bin, w as usize, h as usize);
        fill_holes(&mut bin, &conf, w as usize, h as usize);

        // 4) 轮廓带连续 alpha：边界窄带用置信度做亚像素柔边
        let alpha = refine_alpha(&bin, &conf, w as usize, h as usize, radius);

        Ok(Matte {
            alpha,
            elapsed_ms: started.elapsed().as_millis(),
        })
    }
}

/// 限边缩放成工作图（原图长边超过 `MAX_DIM` 时等比缩小）。
pub fn make_work_image(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let long = w.max(h);
    if long <= MAX_DIM {
        return img.clone();
    }
    let k = MAX_DIM as f32 / long as f32;
    let nw = ((w as f32 * k).round() as u32).max(1);
    let nh = ((h as f32 * k).round() as u32).max(1);
    imageops::resize(img, nw, nh, imageops::FilterType::CatmullRom)
}

/// 双线性缩放单通道浮点图（避免 8 位往返量化细发丝置信度）。
pub fn resize_f32(src: &[f32], sw: usize, sh: usize, tw: usize, th: usize) -> Vec<f32> {
    if sw == tw && sh == th {
        return src.to_vec();
    }
    let mut out = vec![0f32; tw * th];
    let sx = sw as f32 / tw as f32;
    let sy = sh as f32 / th as f32;
    for y in 0..th {
        let fy = ((y as f32 + 0.5) * sy - 0.5).max(0.0).min((sh - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = fy - y0 as f32;
        for x in 0..tw {
            let fx = ((x as f32 + 0.5) * sx - 0.5).max(0.0).min((sw - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = fx - x0 as f32;
            let top = src[y0 * sw + x0] * (1.0 - wx) + src[y0 * sw + x1] * wx;
            let bottom = src[y1 * sw + x0] * (1.0 - wx) + src[y1 * sw + x1] * wx;
            out[y * tw + x] = top * (1.0 - wy) + bottom * wy;
        }
    }
    out
}

/// 亮度分量（0–1），作为导向滤波引导图。
fn luminance(img: &RgbaImage) -> Vec<f32> {
    img.pixels()
        .map(|p| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0)
        .collect()
}

/// 可分离滑动窗口均值（前缀和，O(N)，边界窗口收缩）。
pub fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0f32; w * h];
    let mut out = vec![0f32; w * h];
    let r = r.max(1);
    let mut pre = vec![0f64; w.max(h) + 1];
    for y in 0..h {
        let row = y * w;
        pre[0] = 0.0;
        for x in 0..w {
            pre[x + 1] = pre[x] + src[row + x] as f64;
        }
        for x in 0..w {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(w);
            tmp[row + x] = ((pre[x1] - pre[x0]) / (x1 - x0) as f64) as f32;
        }
    }
    for x in 0..w {
        pre[0] = 0.0;
        for y in 0..h {
            pre[y + 1] = pre[y] + tmp[y * w + x] as f64;
        }
        for y in 0..h {
            let y0 = y.saturating_sub(r);
            let y1 = (y + r + 1).min(h);
            out[y * w + x] = ((pre[y1] - pre[y0]) / (y1 - y0) as f64) as f32;
        }
    }
    out
}

/// 灰度导向滤波：q = meanA·I + meanB（I 为引导图，p 为输入置信度）。
pub fn guided_filter(
    conf: &[f32],
    lum: &[f32],
    w: usize,
    h: usize,
    r: usize,
    eps: f32,
) -> Vec<f32> {
    let n = w * h;
    let mean_i = box_blur(lum, w, h, r);
    let mean_p = box_blur(conf, w, h, r);
    let mut ip = vec![0f32; n];
    let mut ii = vec![0f32; n];
    for i in 0..n {
        ip[i] = lum[i] * conf[i];
        ii[i] = lum[i] * lum[i];
    }
    let mean_ip = box_blur(&ip, w, h, r);
    let mean_ii = box_blur(&ii, w, h, r);
    let mut a = vec![0f32; n];
    let mut b = vec![0f32; n];
    for j in 0..n {
        let var_i = (mean_ii[j] - mean_i[j] * mean_i[j]).max(0.0);
        a[j] = (mean_ip[j] - mean_i[j] * mean_p[j]) / (var_i + eps);
        b[j] = mean_p[j] - a[j] * mean_i[j];
    }
    let mean_a = box_blur(&a, w, h, r);
    let mean_b = box_blur(&b, w, h, r);
    (0..n)
        .map(|k| (mean_a[k] * lum[k] + mean_b[k]).clamp(0.0, 1.0))
        .collect()
}

/// 滞后阈值二值化：强种子 8 邻域连通扩展弱置信，孤立弱噪声丢弃。
pub fn hysteresis_bin(conf: &[f32], w: usize, h: usize, strong: f32, weak: f32) -> Vec<u8> {
    let n = w * h;
    let mut bin = vec![0u8; n];
    let mut pending = vec![0u8; n];
    for i in 0..n {
        if conf[i] >= strong {
            bin[i] = 1;
        } else if conf[i] >= weak {
            pending[i] = 1;
        }
    }
    let mut stack: Vec<usize> = (0..n).filter(|&i| bin[i] == 1).collect();
    while let Some(p) = stack.pop() {
        let x = p % w;
        let y = p / w;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let q = ny as usize * w + nx as usize;
                if pending[q] == 1 {
                    pending[q] = 0;
                    bin[q] = 1;
                    stack.push(q);
                }
            }
        }
    }
    bin
}

/// 3×3 中值（二值）去噪：前景需至少 5 邻居，细发丝只需 2。
pub fn median_filter3(bin: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            let mut n = 0u32;
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    n += bin[yy * w + xx] as u32;
                }
            }
            let idx = y * w + x;
            let total = ((x1 - x0 + 1) * (y1 - y0 + 1)) as u32;
            let need = if bin[idx] == 1 { 2u32 } else { 5u32 }.min(total.div_ceil(2));
            out[idx] = if n >= need { 1 } else { 0 };
        }
    }
    out
}

/// 贴边补实：人像被画面裁断时补齐边缘过渡带内与人体纵向相连的缺口。
pub fn solidify_borders(bin: &mut [u8], conf: &[f32], w: usize, h: usize) {
    let band_y = ((h as f32 * 0.05).round() as usize).max(8);
    let band_x = ((w as f32 * 0.05).round() as usize).max(8);
    let look = ((h as f32 * 0.08).round() as usize).max(48);

    // 四条边人像占比：任一侧超过 25% 视为人像被画面裁断
    let edge_frac = |count: usize, total: usize| count as f32 / total.max(1) as f32;
    let mut top = 0usize;
    let mut bottom = 0usize;
    for y in 0..band_y.min(h) {
        for x in 0..w {
            top += bin[y * w + x] as usize;
            bottom += bin[(h - 1 - y) * w + x] as usize;
        }
    }
    let mut left = 0usize;
    let mut right = 0usize;
    for x in 0..band_x.min(w) {
        for y in 0..h {
            left += bin[y * w + x] as usize;
            right += bin[y * w + (w - 1 - x)] as usize;
        }
    }
    let cut_top = edge_frac(top, w * band_y.min(h)) >= 0.25;
    let cut_bottom = edge_frac(bottom, w * band_y.min(h)) >= 0.25;
    let cut_left = edge_frac(left, h * band_x.min(w)) >= 0.25;
    let cut_right = edge_frac(right, h * band_x.min(w)) >= 0.25;

    // 纵向邻近判定：向上/向下 look 窗口内有人体前景才补
    let has_near = |x: usize, y: usize| -> bool {
        let y_lo = y.saturating_sub(look);
        let y_hi = (y + look).min(h - 1);
        for yy in y_lo..=y_hi {
            if bin[yy * w + x] == 1 {
                return true;
            }
        }
        false
    };

    let mut fill = Vec::new();
    if cut_bottom {
        for y in (h - band_y.min(h))..h {
            for x in 0..w {
                let i = y * w + x;
                if bin[i] == 0 && conf[i] >= 0.2 && has_near(x, y) {
                    fill.push(i);
                }
            }
        }
    }
    if cut_top {
        for y in 0..band_y.min(h) {
            for x in 0..w {
                let i = y * w + x;
                if bin[i] == 0 && conf[i] >= 0.2 && has_near(x, y) {
                    fill.push(i);
                }
            }
        }
    }
    let has_horizontal = |x: usize, y: usize| -> bool {
        let x_lo = x.saturating_sub(look);
        let x_hi = (x + look).min(w - 1);
        (x_lo..=x_hi).any(|xx| bin[y * w + xx] == 1)
    };
    if cut_left {
        for x in 0..band_x.min(w) {
            for y in 0..h {
                let i = y * w + x;
                if bin[i] == 0 && conf[i] >= 0.2 && has_horizontal(x, y) {
                    fill.push(i);
                }
            }
        }
    }
    if cut_right {
        for x in (w - band_x.min(w))..w {
            for y in 0..h {
                let i = y * w + x;
                if bin[i] == 0 && conf[i] >= 0.2 && has_horizontal(x, y) {
                    fill.push(i);
                }
            }
        }
    }
    for i in fill {
        bin[i] = 1;
    }
}

/// 连通域清理：保留最大连通域与不小于其 3%（且 ≥50px）的次要连通域。
pub fn clean_components(bin: &[u8], w: usize, h: usize) -> Vec<u8> {
    let n = w * h;
    let mut label = vec![0u32; n];
    let mut sizes = vec![0usize];
    let mut cur = 0u32;
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..n {
        if bin[start] != 1 || label[start] != 0 {
            continue;
        }
        cur += 1;
        sizes.push(0);
        stack.push(start);
        label[start] = cur;
        while let Some(p) = stack.pop() {
            sizes[cur as usize] += 1;
            let x = p % w;
            let y = p / w;
            let push = |q: usize, label: &mut Vec<u32>, stack: &mut Vec<usize>| {
                if bin[q] == 1 && label[q] == 0 {
                    label[q] = cur;
                    stack.push(q);
                }
            };
            if x > 0 {
                push(p - 1, &mut label, &mut stack);
            }
            if x + 1 < w {
                push(p + 1, &mut label, &mut stack);
            }
            if y > 0 {
                push(p - w, &mut label, &mut stack);
            }
            if y + 1 < h {
                push(p + w, &mut label, &mut stack);
            }
            for dy in [-1i32, 1] {
                let ny = y as i32 + dy;
                if ny < 0 || ny >= h as i32 {
                    continue;
                }
                for dx in [-1i32, 1] {
                    let nx = x as i32 + dx;
                    if nx < 0 || nx >= w as i32 {
                        continue;
                    }
                    push(ny as usize * w + nx as usize, &mut label, &mut stack);
                }
            }
        }
    }
    if cur <= 1 {
        return bin.to_vec();
    }
    let biggest = (1..=cur as usize)
        .max_by_key(|&c| sizes[c])
        .unwrap_or(1);
    let min_keep = ((sizes[biggest] as f32 * 0.03) as usize).max(50);
    let mut keep = vec![false; cur as usize + 1];
    keep[biggest] = true;
    for c in 1..=cur as usize {
        if sizes[c] >= min_keep {
            keep[c] = true;
        }
    }
    (0..n)
        .map(|i| if keep[label[i] as usize] { bin[i] } else { 0 })
        .collect()
}

/// 补洞：外部背景不可达的内部空洞（置信度 ≥0.35）填为前景。
pub fn fill_holes(bin: &mut [u8], conf: &[f32], w: usize, h: usize) {
    let n = w * h;
    let mut reach = vec![0u8; n];
    let mut stack: Vec<usize> = Vec::new();
    let push = |p: usize, reach: &mut Vec<u8>, stack: &mut Vec<usize>, bin: &[u8]| {
        if bin[p] == 0 && reach[p] == 0 {
            reach[p] = 1;
            stack.push(p);
        }
    };
    for x in 0..w {
        push(x, &mut reach, &mut stack, bin);
        push((h - 1) * w + x, &mut reach, &mut stack, bin);
    }
    for y in 0..h {
        push(y * w, &mut reach, &mut stack, bin);
        push(y * w + w - 1, &mut reach, &mut stack, bin);
    }
    while let Some(p) = stack.pop() {
        let x = p % w;
        let y = p / w;
        if x > 0 {
            push(p - 1, &mut reach, &mut stack, bin);
        }
        if x + 1 < w {
            push(p + 1, &mut reach, &mut stack, bin);
        }
        if y > 0 {
            push(p - w, &mut reach, &mut stack, bin);
        }
        if y + 1 < h {
            push(p + w, &mut reach, &mut stack, bin);
        }
    }
    for i in 0..n {
        if bin[i] == 0 && reach[i] == 0 && conf[i] >= 0.35 {
            bin[i] = 1;
        }
    }
}

/// 轮廓带连续 alpha：前景实心区 255、背景 0，边界窄带按置信度做柔边。
pub fn refine_alpha(bin: &[u8], conf: &[f32], w: usize, h: usize, radius: usize) -> GrayImage {
    let bins: Vec<f32> = bin.iter().map(|&b| b as f32).collect();
    let density = box_blur(&bins, w, h, radius);
    let mut out = GrayImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let a = if density[i] > 0.995 && conf[i] >= 0.7 {
                1.0
            } else if density[i] < 0.005 && conf[i] <= 0.15 {
                0.0
            } else {
                // 边界带：置信度与二值结果混合，横向边缘平滑过渡
                let soft = conf[i].clamp(0.0, 1.0);
                if bin[i] == 1 {
                    soft.max(0.35)
                } else {
                    soft * 0.6
                }
            };
            out.put_pixel(x as u32, y as u32, Luma([(a * 255.0).round() as u8]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 双线性缩放保持常数() {
        let src = vec![0.5f32; 4 * 4];
        let out = resize_f32(&src, 4, 4, 9, 7);
        assert_eq!(out.len(), 63);
        assert!(out.iter().all(|v| (v - 0.5).abs() < 1e-6));
    }

    #[test]
    fn 双线性缩放同尺寸原样返回() {
        let src = vec![0.1f32, 0.9];
        assert_eq!(resize_f32(&src, 2, 1, 2, 1), src);
    }

    #[test]
    fn 中值滤波去掉孤立点() {
        let w = 5;
        let mut bin = vec![0u8; w * w];
        for y in 2..5 {
            for x in 2..5 {
                bin[y * w + x] = 1;
            }
        }
        bin[0] = 1; // 角落孤立点
        let out = median_filter3(&bin, w, w);
        assert_eq!(out[0], 0);
        assert_eq!(out[3 * w + 3], 1);
    }

    #[test]
    fn 连通域清理丢弃小噪点() {
        let w = 20;
        let h = 20;
        let mut bin = vec![0u8; w * h];
        for y in 5..15 {
            for x in 5..15 {
                bin[y * w + x] = 1;
            }
        }
        bin[0] = 1;
        bin[1] = 1;
        let out = clean_components(&bin, w, h);
        assert_eq!(out[0], 0);
        assert_eq!(out[10 * w + 10], 1);
    }

    #[test]
    fn 补洞填满内部空洞() {
        let w = 9;
        let h = 9;
        // 实心前景 + 中心空洞
        let mut bin = vec![1u8; w * h];
        bin[4 * w + 4] = 0;
        let conf = vec![0.9f32; w * h];
        fill_holes(&mut bin, &conf, w, h);
        assert_eq!(bin[4 * w + 4], 1);
    }

    #[test]
    fn 滞后阈值丢弃不连通弱噪声() {
        let w = 6;
        let h = 6;
        let mut conf = vec![0.1f32; w * h];
        for y in 1..3 {
            for x in 1..3 {
                conf[y * w + x] = 0.9;
            }
        }
        conf[5 * w + 5] = 0.4;
        let bin = hysteresis_bin(&conf, w, h, 0.5, 0.35);
        assert_eq!(bin[5 * w + 5], 0);
        assert_eq!(bin[1 * w + 1], 1);
    }

    #[test]
    fn 导向滤波在纯色引导下保持均值() {
        let w = 8;
        let h = 8;
        let conf = vec![0.5f32; w * h];
        let lum = vec![0.5f32; w * h];
        let out = guided_filter(&conf, &lum, w, h, 4, 8e-4);
        assert_eq!(out.len(), w * h);
        assert!(out.iter().all(|v| (*v - 0.5).abs() < 1e-3));
    }

    /// 真模型端到端：需要 `native/assets/models/hivision_modnet.onnx`。
    /// 手动运行：`cargo test -p haoyue-core -- --ignored --nocapture`
    #[test]
    #[ignore = "需要 24.7MB 模型，手动触发"]
    fn 模型可装载并推理() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../assets/models/hivision_modnet.onnx");
        assert!(path.is_file(), "缺少模型：{}", path.display());
        let seg = Segmenter::load(&path).expect("模型装载失败");
        let mut img = RgbaImage::from_pixel(300, 400, image::Rgba([245, 245, 245, 255]));
        for y in 120..380 {
            for x in 100..200 {
                img.put_pixel(x, y, image::Rgba([230, 190, 160, 255]));
            }
        }
        let matte = seg.matte(&img).expect("推理失败");
        assert_eq!(matte.alpha.dimensions(), (300, 400));
        let fg = matte.alpha.pixels().filter(|p| p[0] > 128).count();
        println!(
            "抠图耗时 {}ms，前景像素 {} / {}",
            matte.elapsed_ms,
            fg,
            matte.alpha.pixels().len()
        );
        assert!(fg > 0, "应至少识别出一部分前景");
    }
}
