//! 相纸排版引擎。
//!
//! 版面参数为实测标定值（300DPI）：间距固定 2.4mm(28px)、四边安全边距 5mm(59px)。
//! 这里只做纯几何计算，具体绘制（缩放、裁切线）由 UI 层按 [`Placement`] 执行，
//! 因此可以在无图形环境下的单元测试里逐项校验行列与坐标。

/// 300DPI 下每毫米像素数。
pub const MM300: f32 = 300.0 / 25.4;
/// 横纵间距 2.4mm → 28px。
pub const GAP: u32 = 28;
/// 四边安全边距 5mm → 59px。
pub const MARGIN: u32 = 59;

/// 相纸定义（像素尺寸均为 300DPI）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paper {
    pub key: &'static str,
    pub name: &'static str,
    pub w: u32,
    pub h: u32,
}

pub const PAPERS: &[Paper] = &[
    Paper {
        key: "6inch",
        name: "六寸横版",
        w: 1800,
        h: 1200,
    },
    Paper {
        key: "a4",
        name: "A4 竖版",
        w: 2480,
        h: 3508,
    },
    Paper {
        key: "b5",
        name: "B5 竖版",
        w: 2149,
        h: 3035,
    },
    Paper {
        key: "a5",
        name: "A5 竖版",
        w: 1748,
        h: 2480,
    },
    Paper {
        key: "a3",
        name: "A3 竖版",
        w: 3508,
        h: 4961,
    },
];

/// 按 key 取相纸，未知回退六寸（与 JS 版一致）。
pub fn paper(key: &str) -> Paper {
    PAPERS
        .iter()
        .copied()
        .find(|p| p.key.eq_ignore_ascii_case(key))
        .unwrap_or(PAPERS[0])
}

/// 返回横/竖放后的相纸：横版交换宽高，名称加后缀便于导出命名。
pub fn paper_oriented(key: &str, landscape: bool) -> Paper {
    let p = paper(key);
    if !landscape || p.w >= p.h {
        return p;
    }
    Paper {
        key: p.key,
        name: if p.name.contains("横版") {
            p.name
        } else if p.name.contains("竖版") {
            // 静态字符串有限，直接映射常见名称
            match p.key {
                "a4" => "A4 横版",
                "b5" => "B5 横版",
                "a5" => "A5 横版",
                "a3" => "A3 横版",
                _ => "横版",
            }
        } else {
            "横版"
        },
        w: p.h,
        h: p.w,
    }
}

/// 版面间距与边距覆盖项，缺省用标定值。
#[derive(Debug, Clone, Copy, Default)]
pub struct Opts {
    pub gap_x: Option<u32>,
    pub gap_y: Option<u32>,
    pub margin_x: Option<u32>,
    pub margin_y: Option<u32>,
    /// 相纸横向放置（宽高互换）
    pub landscape: bool,
}

impl Opts {
    fn gaps(&self) -> (u32, u32) {
        (self.gap_x.unwrap_or(GAP), self.gap_y.unwrap_or(GAP))
    }
    fn margins(&self) -> (u32, u32) {
        (
            self.margin_x.unwrap_or(MARGIN),
            self.margin_y.unwrap_or(MARGIN),
        )
    }
}

/// 一种行列网格布局。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
    pub w: u32,
    pub h: u32,
    pub n: u32,
    pub waste: i64,
}

/// 单版可容纳的网格与容量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    pub cols: u32,
    pub rows: u32,
    pub capacity: u32,
}

/// 一张照片在相纸上的落位（`rotated` 表示源图已旋转 90°）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub cell: usize,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub rotated: bool,
}

/// 一页相纸的排版计划。
#[derive(Debug, Clone, PartialEq)]
pub struct PagePlan {
    pub placements: Vec<Placement>,
    pub rows_used: u32,
    pub count: u32,
}

/// 批量逐格排版结果（一版放不下自动分页）。
#[derive(Debug, Clone, PartialEq)]
pub struct BatchPlan {
    pub pages: Vec<PagePlan>,
    pub cols: u32,
    pub capacity: u32,
    pub total: u32,
    pub width: u32,
    pub height: u32,
}

/// 分组排版中的一组（多人合照版：每组一张照片独立铺满一条横带）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupInfo {
    pub grid: Grid,
    pub rotated: bool,
    pub top: i32,
    pub height: u32,
    pub start_x: i32,
    pub start_y: i32,
}

/// 分组排版结果。
#[derive(Debug, Clone, PartialEq)]
pub struct GroupsPlan {
    pub groups: Vec<GroupInfo>,
    pub placements: Vec<Placement>,
    pub total: u32,
    pub width: u32,
    pub height: u32,
    pub rotated: bool,
}

/// 精确张数排版结果（同照片 1–4 张，整版居中）。
#[derive(Debug, Clone, PartialEq)]
pub struct ExactPlan {
    pub placements: Vec<Placement>,
    pub grid: Grid,
    pub rotated: bool,
    pub width: u32,
    pub height: u32,
}

fn round_i32(v: f32) -> i32 {
    v.round() as i32
}

/// 在可用区域内选出容纳张数最多的「不旋转」网格；张数相同取余料更少者。
pub fn best_layout(pw: u32, ph: u32, sheet_w: u32, sheet_h: u32, opts: &Opts) -> Option<Grid> {
    let (gap_x, gap_y) = opts.gaps();
    let (m_x, m_y) = opts.margins();
    let avail_w = sheet_w.saturating_sub(2 * m_x) as i64;
    let avail_h = sheet_h.saturating_sub(2 * m_y) as i64;
    let mut best: Option<Grid> = None;
    for cols in 1..=24u32 {
        for rows in 1..=24u32 {
            let tw = cols * pw + (cols - 1) * gap_x;
            let th = rows * ph + (rows - 1) * gap_y;
            if tw as i64 > avail_w || th as i64 > avail_h {
                continue;
            }
            let n = cols * rows;
            let waste = avail_w * avail_h - (tw as i64) * (th as i64);
            let better = match best {
                None => true,
                Some(b) => n > b.n || (n == b.n && waste < b.waste),
            };
            if better {
                best = Some(Grid {
                    cols,
                    rows,
                    w: pw,
                    h: ph,
                    n,
                    waste,
                });
            }
        }
    }
    best
}

/// 单版网格容量（列/行各自向下取整，至少 1）。
pub fn sheet_capacity(cell_w: u32, cell_h: u32, paper_key: &str, opts: &Opts) -> Capacity {
    let p = paper_oriented(paper_key, opts.landscape);
    let (gap_x, gap_y) = opts.gaps();
    let (m_x, m_y) = opts.margins();
    let avail_w = p.w.saturating_sub(2 * m_x) + gap_x;
    let avail_h = p.h.saturating_sub(2 * m_y) + gap_y;
    let cols = (avail_w / (cell_w + gap_x)).max(1);
    let rows = (avail_h / (cell_h + gap_y)).max(1);
    Capacity {
        cols,
        rows,
        capacity: cols * rows,
    }
}

/// 批量逐格排版：按顺序填格，一版放不下自动分页；每页首行统一锚定 5mm。
pub fn layout_batch(
    cell_w: u32,
    cell_h: u32,
    count: u32,
    paper_key: &str,
    opts: &Opts,
) -> Option<BatchPlan> {
    if count == 0 {
        return None;
    }
    let p = paper_oriented(paper_key, opts.landscape);
    let (gap_x, gap_y) = opts.gaps();
    let (m_x, m_y) = opts.margins();
    let cap = sheet_capacity(cell_w, cell_h, paper_key, opts);
    let avail_w = p.w.saturating_sub(2 * m_x);
    let avail_h = p.h.saturating_sub(2 * m_y);
    if cell_w > avail_w || cell_h > avail_h {
        return None;
    }
    let grid_w = cap.cols * cell_w + (cap.cols - 1) * gap_x;
    let start_x = m_x as i32 + round_i32((avail_w as f32 - grid_w as f32) / 2.0);
    let start_y = m_y as i32;

    let mut pages = Vec::new();
    let mut placed = 0u32;
    while placed < count {
        let take = (count - placed).min(cap.capacity);
        let rows_used = take.div_ceil(cap.cols);
        let mut placements = Vec::with_capacity(take as usize);
        for i in 0..take {
            let x = start_x + (i % cap.cols) as i32 * (cell_w as i32 + gap_x as i32);
            let y = start_y + (i / cap.cols) as i32 * (cell_h as i32 + gap_y as i32);
            placements.push(Placement {
                cell: (placed + i) as usize,
                x,
                y,
                w: cell_w,
                h: cell_h,
                rotated: false,
            });
        }
        pages.push(PagePlan {
            placements,
            rows_used,
            count: take,
        });
        placed += take;
    }

    Some(BatchPlan {
        pages,
        cols: cap.cols,
        capacity: cap.capacity,
        total: count,
        width: p.w,
        height: p.h,
    })
}

/// 分组排版：版面纵向均分 N 组，每组一张照片独立铺满一条横带。
pub fn layout_groups(
    cell_w: u32,
    cell_h: u32,
    n: u32,
    paper_key: &str,
    opts: &Opts,
) -> Option<GroupsPlan> {
    if n == 0 {
        return None;
    }
    let p = paper_oriented(paper_key, opts.landscape);
    let (gap_x, gap_y) = opts.gaps();
    let (_, m_y) = opts.margins();
    let avail_h = p.h.saturating_sub(2 * m_y);
    let group_h = (avail_h as i64 - (n as i64 - 1) * gap_y as i64) / n as i64;
    if group_h < 40 {
        return None;
    }
    let group_h = group_h as u32;
    let avail_w = p.w.saturating_sub(2 * opts.margin_x.unwrap_or(MARGIN));

    let mut groups = Vec::with_capacity(n as usize);
    let mut placements = Vec::new();
    let mut total = 0u32;
    let mut any_rotated = false;

    for i in 0..n {
        // bestLayout 会再扣 2×marginY，这里先补回以保持「组高」语义
        let side_opts = Opts {
            margin_x: None,
            margin_y: Some(m_y),
            ..*opts
        };
        let mut rotated = false;
        let mut grid = best_layout(cell_w, cell_h, p.w, group_h + 2 * m_y, &side_opts);
        if grid.is_none() && cell_w != cell_h {
            grid = best_layout(cell_h, cell_w, p.w, group_h + 2 * m_y, &side_opts);
            rotated = grid.is_some();
        }
        let grid = grid?;
        any_rotated |= rotated;

        let (cw, ch) = if rotated {
            (cell_h, cell_w)
        } else {
            (cell_w, cell_h)
        };
        let tw = grid.cols * cw + (grid.cols - 1) * gap_x;
        let th = grid.rows * ch + (grid.rows - 1) * gap_y;
        let start_x =
            opts.margin_x.unwrap_or(MARGIN) as i32 + round_i32((avail_w as f32 - tw as f32) / 2.0);
        let start_y = m_y as i32
            + round_i32(i as f32 * (group_h + gap_y) as f32 + (group_h as f32 - th as f32) / 2.0);

        for r in 0..grid.rows {
            for c in 0..grid.cols {
                placements.push(Placement {
                    cell: i as usize,
                    x: start_x + c as i32 * (cw as i32 + gap_x as i32),
                    y: start_y + r as i32 * (ch as i32 + gap_y as i32),
                    w: cw,
                    h: ch,
                    rotated,
                });
            }
        }
        total += grid.n;
        groups.push(GroupInfo {
            grid,
            rotated,
            top: start_y,
            height: th,
            start_x,
            start_y,
        });
    }

    Some(GroupsPlan {
        groups,
        placements,
        total,
        width: p.w,
        height: p.h,
        rotated: any_rotated,
    })
}

/// 精确张数排版：整版只放 `n` 张同源照片，自动选行列并居中。
pub fn layout_exact(
    cell_w: u32,
    cell_h: u32,
    n: u32,
    paper_key: &str,
    opts: &Opts,
) -> Option<ExactPlan> {
    if n == 0 {
        return None;
    }
    let p = paper_oriented(paper_key, opts.landscape);
    let (gap_x, gap_y) = opts.gaps();
    let (m_x, m_y) = opts.margins();
    let avail_w = p.w.saturating_sub(2 * m_x) as i64;
    let avail_h = p.h.saturating_sub(2 * m_y) as i64;

    let try_orient = |w: u32, h: u32| -> Option<Grid> {
        let mut best: Option<Grid> = None;
        for cols in 1..=n {
            let rows = n.div_ceil(cols);
            let tw = cols * w + (cols - 1) * gap_x;
            let th = rows * h + (rows - 1) * gap_y;
            if tw as i64 > avail_w || th as i64 > avail_h {
                continue;
            }
            let waste = avail_w * avail_h - (tw as i64) * (th as i64);
            let better = match best {
                None => true,
                Some(b) => waste < b.waste,
            };
            if better {
                best = Some(Grid {
                    cols,
                    rows,
                    w,
                    h,
                    n,
                    waste,
                });
            }
        }
        best
    };

    let mut rotated = false;
    let mut grid = try_orient(cell_w, cell_h);
    if grid.is_none() && cell_w != cell_h {
        grid = try_orient(cell_h, cell_w);
        rotated = grid.is_some();
    }
    let grid = grid?;

    let tw = grid.cols * grid.w + (grid.cols - 1) * gap_x;
    let th = grid.rows * grid.h + (grid.rows - 1) * gap_y;
    let start_x = m_x as i32 + round_i32((avail_w as f32 - tw as f32) / 2.0);
    let start_y = m_y as i32 + round_i32((avail_h as f32 - th as f32) / 2.0);

    let mut placements = Vec::with_capacity(n as usize);
    for i in 0..n {
        let col = i % grid.cols;
        let row = i / grid.cols;
        placements.push(Placement {
            cell: i as usize,
            x: start_x + col as i32 * (grid.w as i32 + gap_x as i32),
            y: start_y + row as i32 * (grid.h as i32 + gap_y as i32),
            w: grid.w,
            h: grid.h,
            rotated,
        });
    }

    Some(ExactPlan {
        placements,
        grid,
        rotated,
        width: p.w,
        height: p.h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 六寸一寸排十张() {
        let g = best_layout(295, 413, 1800, 1200, &Opts::default()).unwrap();
        assert_eq!((g.cols, g.rows, g.n), (5, 2, 10));
    }

    #[test]
    fn a4一寸排四十九张() {
        let g = best_layout(295, 413, 2480, 3508, &Opts::default()).unwrap();
        assert_eq!((g.cols, g.rows, g.n), (7, 7, 49));
    }

    #[test]
    fn 容量与网格一致() {
        let cap = sheet_capacity(295, 413, "a4", &Opts::default());
        assert_eq!((cap.cols, cap.rows, cap.capacity), (7, 7, 49));
    }

    #[test]
    fn 批量分页与首行锚定() {
        // 六寸一寸 10/版，25 张 → 3 页
        let plan = layout_batch(295, 413, 25, "6inch", &Opts::default()).unwrap();
        assert_eq!(plan.pages.len(), 3);
        assert_eq!(plan.pages[0].placements.len(), 10);
        assert_eq!(plan.pages[2].placements.len(), 5);
        assert_eq!(plan.pages[0].placements[0].y, MARGIN as i32);
        assert_eq!(plan.pages[2].placements[0].y, MARGIN as i32);
        // 最后一页 5 张仍在第一行
        assert_eq!(plan.pages[2].rows_used, 1);
    }

    #[test]
    fn 超出可打印区返回空() {
        assert!(layout_batch(3000, 400, 1, "6inch", &Opts::default()).is_none());
    }

    #[test]
    fn 精确张数取最省纸行列() {
        // 六寸放 4 张一寸：3 列×2 行 余料更少，优于 4 列×1 行
        let plan = layout_exact(295, 413, 4, "6inch", &Opts::default()).unwrap();
        assert_eq!((plan.grid.cols, plan.grid.rows), (3, 2));
        assert_eq!(plan.placements.len(), 4);
        // 居中：首张不贴左边距
        assert!(plan.placements[0].x > MARGIN as i32);
    }

    #[test]
    fn 横向相纸宽度交换() {
        let portrait = sheet_capacity(295, 413, "a4", &Opts::default());
        let land = sheet_capacity(
            295,
            413,
            "a4",
            &Opts {
                landscape: true,
                ..Default::default()
            },
        );
        assert_ne!(portrait.capacity, land.capacity);
        assert!(land.cols > land.rows);
        assert_eq!(paper_oriented("a4", true).name, "A4 横版");
    }

    #[test]
    fn 分组排版两组各一条横带() {
        let plan = layout_groups(295, 413, 2, "6inch", &Opts::default()).unwrap();
        assert_eq!(plan.groups.len(), 2);
        // 两组互不重叠
        let (g0, g1) = (plan.groups[0], plan.groups[1]);
        assert!(g1.start_y >= g0.start_y + g0.height as i32);
        // 期望每组 5×2=10 张（六寸宽放 5 列，组高约 481px 放 1 行）
        assert!(plan.total >= 2);
    }
}
