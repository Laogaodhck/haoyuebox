//! 图片合成布局。
//!
//! 三种模式：横向拼接 / 纵向拼接（原尺寸 1:1、垂直主轴居中）、
//! 网格拼图（每格取最大宽高，其余等比 contain 缩放并居中）。

/// 合成模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Horizontal,
    Vertical,
    Grid,
}

impl Mode {
    pub fn from_key(key: &str) -> Mode {
        match key {
            "vertical" => Mode::Vertical,
            "grid" => Mode::Grid,
            _ => Mode::Horizontal,
        }
    }
}

/// 输入尺寸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dim {
    pub w: u32,
    pub h: u32,
}

/// 单张图在画布上的绘制框。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceBox {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
}

/// 布局结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ComposeLayout {
    pub width: u32,
    pub height: u32,
    pub boxes: Vec<PlaceBox>,
}

fn round_i32(v: f32) -> i32 {
    v.round() as i32
}

/// 计算合成布局；空输入返回 None。
pub fn compute_layout(
    dims: &[Dim],
    mode: Mode,
    cols: Option<u32>,
    gap: u32,
) -> Option<ComposeLayout> {
    if dims.is_empty() {
        return None;
    }
    let n = dims.len() as u32;
    match mode {
        Mode::Horizontal | Mode::Vertical => {
            let horiz = mode == Mode::Horizontal;
            let mut cross = 0u32;
            let mut offset = 0u32;
            let mut boxes = Vec::with_capacity(dims.len());
            for d in dims {
                boxes.push(PlaceBox {
                    x: if horiz { offset as i32 } else { 0 },
                    y: if horiz { 0 } else { offset as i32 },
                    w: d.w,
                    h: d.h,
                    scale: 1.0,
                });
                offset += (if horiz { d.w } else { d.h }) + gap;
                cross = cross.max(if horiz { d.h } else { d.w });
            }
            let total = offset - gap;
            for b in &mut boxes {
                if horiz {
                    b.y = round_i32((cross as f32 - b.h as f32) / 2.0);
                } else {
                    b.x = round_i32((cross as f32 - b.w as f32) / 2.0);
                }
            }
            Some(if horiz {
                ComposeLayout {
                    width: total,
                    height: cross,
                    boxes,
                }
            } else {
                ComposeLayout {
                    width: cross,
                    height: total,
                    boxes,
                }
            })
        }
        Mode::Grid => {
            let cols = cols.unwrap_or(1).clamp(1, n);
            let cell_w = dims.iter().map(|d| d.w).max().unwrap_or(0);
            let cell_h = dims.iter().map(|d| d.h).max().unwrap_or(0);
            let rows = n.div_ceil(cols);
            let boxes = dims
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let scale = (cell_w as f32 / d.w as f32).min(cell_h as f32 / d.h as f32);
                    let bw = (d.w as f32 * scale).round() as u32;
                    let bh = (d.h as f32 * scale).round() as u32;
                    let cx = (i as u32 % cols) * (cell_w + gap);
                    let cy = (i as u32 / cols) * (cell_h + gap);
                    PlaceBox {
                        x: cx as i32 + round_i32((cell_w as f32 - bw as f32) / 2.0),
                        y: cy as i32 + round_i32((cell_h as f32 - bh as f32) / 2.0),
                        w: bw,
                        h: bh,
                        scale,
                    }
                })
                .collect();
            Some(ComposeLayout {
                width: cols * cell_w + (cols - 1) * gap,
                height: rows * cell_h + (rows - 1) * gap,
                boxes,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIMS: [Dim; 3] = [
        Dim { w: 100, h: 50 },
        Dim { w: 80, h: 80 },
        Dim { w: 60, h: 40 },
    ];

    #[test]
    fn 横向拼接() {
        let l = compute_layout(&DIMS, Mode::Horizontal, Some(3), 10).unwrap();
        assert_eq!((l.width, l.height), (260, 80));
        assert_eq!((l.boxes[0].x, l.boxes[0].y), (0, 15));
        assert_eq!((l.boxes[1].x, l.boxes[1].y), (110, 0));
        assert_eq!((l.boxes[2].x, l.boxes[2].y), (200, 20));
        assert!(l.boxes.iter().all(|b| b.scale == 1.0));
    }

    #[test]
    fn 纵向拼接() {
        let l = compute_layout(&DIMS, Mode::Vertical, Some(3), 10).unwrap();
        assert_eq!((l.width, l.height), (100, 190));
        assert_eq!((l.boxes[0].x, l.boxes[0].y), (0, 0));
        assert_eq!((l.boxes[1].x, l.boxes[1].y), (10, 60));
        assert_eq!((l.boxes[2].x, l.boxes[2].y), (20, 150));
    }

    #[test]
    fn 间距为零与单张() {
        let l = compute_layout(
            &[Dim { w: 50, h: 50 }, Dim { w: 50, h: 50 }],
            Mode::Horizontal,
            None,
            0,
        )
        .unwrap();
        assert_eq!((l.width, l.height), (100, 50));
        assert_eq!(l.boxes[1].x, 50);

        let s = compute_layout(&[Dim { w: 120, h: 90 }], Mode::Horizontal, None, 8).unwrap();
        assert_eq!((s.width, s.height, s.boxes.len()), (120, 90, 1));
    }

    #[test]
    fn 空输入返回空() {
        assert!(compute_layout(&[], Mode::Horizontal, None, 8).is_none());
    }

    #[test]
    fn 网格拼图() {
        let l = compute_layout(&DIMS, Mode::Grid, Some(2), 10).unwrap();
        assert_eq!((l.width, l.height), (210, 170));
        assert_eq!((l.boxes[0].x, l.boxes[0].y), (0, 15));
        assert_eq!((l.boxes[1].x, l.boxes[1].y), (120, 0));
        let b2 = l.boxes[2];
        assert_eq!((b2.w, b2.h), (100, 67));
        assert_eq!((b2.x, b2.y), (0, 97));
    }

    #[test]
    fn 网格小图放大填满() {
        let l = compute_layout(
            &[Dim { w: 100, h: 80 }, Dim { w: 20, h: 10 }],
            Mode::Grid,
            Some(1),
            0,
        )
        .unwrap();
        assert_eq!((l.width, l.height), (100, 160));
        assert_eq!((l.boxes[1].w, l.boxes[1].h), (100, 50));
        assert_eq!(l.boxes[1].y, 95);
    }

    #[test]
    fn 网格列数钳制() {
        let g1 = compute_layout(
            &[Dim { w: 10, h: 10 }, Dim { w: 10, h: 10 }],
            Mode::Grid,
            Some(0),
            5,
        )
        .unwrap();
        assert_eq!((g1.width, g1.height), (10, 25));

        let g9 = compute_layout(
            &[Dim { w: 10, h: 10 }, Dim { w: 10, h: 10 }],
            Mode::Grid,
            Some(9),
            5,
        )
        .unwrap();
        assert_eq!((g9.width, g9.height), (25, 10));

        let gd = compute_layout(&[Dim { w: 10, h: 10 }; 4], Mode::Grid, None, 0).unwrap();
        assert_eq!((gd.width, gd.height), (10, 40));
    }
}
