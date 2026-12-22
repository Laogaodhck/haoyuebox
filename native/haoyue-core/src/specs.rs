//! 证件照规格模板库。
//!
//! 每个模板给出毫米尺寸、300DPI 标准像素与头部参考线（占照片高度比例），
//! 供规格裁剪与导出使用。

/// 头部参考线：头顶 / 眼睛 / 下巴在照片高度上的相对位置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadLines {
    pub top: f32,
    pub eye: f32,
    pub chin: f32,
}

/// 一种证件照规格。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub mm_w: f32,
    pub mm_h: f32,
    pub px_w: u32,
    pub px_h: u32,
    pub dpi: u32,
    pub head: HeadLines,
}

#[allow(clippy::too_many_arguments)]
const fn spec(
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    mm_w: f32,
    mm_h: f32,
    px_w: u32,
    px_h: u32,
    top: f32,
    eye: f32,
    chin: f32,
) -> Spec {
    Spec {
        id,
        name,
        desc,
        mm_w,
        mm_h,
        px_w,
        px_h,
        dpi: 300,
        head: HeadLines { top, eye, chin },
    }
}

/// 全部内置规格。
pub const SPECS: &[Spec] = &[
    spec(
        "1inch", "一寸", "25×35mm", 25.0, 35.0, 295, 413, 0.10, 0.42, 0.72,
    ),
    spec(
        "2inch-s",
        "小二寸",
        "33×48mm",
        33.0,
        48.0,
        390,
        567,
        0.08,
        0.40,
        0.74,
    ),
    spec(
        "2inch", "二寸", "35×49mm", 35.0, 49.0, 413, 579, 0.08, 0.40, 0.74,
    ),
    spec(
        "2inch-l",
        "大二寸",
        "35×53mm",
        35.0,
        53.0,
        413,
        626,
        0.08,
        0.38,
        0.76,
    ),
    spec(
        "passport", "护照", "33×48mm", 33.0, 48.0, 390, 567, 0.08, 0.40, 0.76,
    ),
    spec(
        "visa", "签证", "51×51mm", 51.0, 51.0, 600, 600, 0.12, 0.44, 0.76,
    ),
    spec(
        "driver",
        "驾驶证",
        "22×32mm",
        22.0,
        32.0,
        260,
        378,
        0.14,
        0.44,
        0.72,
    ),
    spec(
        "social",
        "社保照",
        "26×32mm",
        26.0,
        32.0,
        307,
        378,
        0.12,
        0.42,
        0.72,
    ),
];

/// 按 id 取规格，未知 id 回退到第一种（与 `SpecUtil.byId` 一致）。
pub fn by_id(id: &str) -> &'static Spec {
    SPECS.iter().find(|s| s.id == id).unwrap_or(&SPECS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 内置规格数量与顺序稳定() {
        assert_eq!(SPECS.len(), 8);
        assert_eq!(SPECS[0].id, "1inch");
        assert_eq!(SPECS[7].id, "social");
    }

    #[test]
    fn 像素与毫米在300dpi下自洽() {
        for s in SPECS {
            let w = crate::units::mm_to_px(s.mm_w, s.dpi);
            let h = crate::units::mm_to_px(s.mm_h, s.dpi);
            // 模板像素按毫米取整（如 51mm 在 300dpi 下为 602px，模板取 600），允许 3px 误差
            assert!(w.abs_diff(s.px_w) <= 3, "{} 宽 {} vs {}", s.id, w, s.px_w);
            assert!(h.abs_diff(s.px_h) <= 3, "{} 高 {} vs {}", s.id, h, s.px_h);
        }
    }

    #[test]
    fn 未知id回退首个规格() {
        assert_eq!(by_id("nope").id, "1inch");
    }
}
