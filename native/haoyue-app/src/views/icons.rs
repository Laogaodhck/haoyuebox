//! 自绘线性图标：统一 16×16 网格、1.4px 描边，不依赖系统 emoji 字体。
//!
//! 原先用 📂🖨 等 emoji 作按钮图标，在不同机器上会回退成缺字方框或风格不一的
//! 彩色表情；改为 `Painter` 直接绘制后，深/浅主题都能得到一致的单色线性图标。

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ChevronLeft,
    ChevronRight,
    Folder,
    Image,
    FileText,
    Download,
    Upload,
    Plus,
    Save,
    Trash,
    Stop,
    Close,
    Refresh,
    Copy,
    Print,
    Settings,
    Theme,
    Search,
    Text,
    Archive,
    Extract,
    Scissors,
    Play,
    Check,
    Info,
}

/// 在 `rect` 内居中绘制图标；`stroke_width` 按 16px 图标时的像素宽度传入，大图标自动等比放大。
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke_width: f32) {
    let side = rect.width().min(rect.height());
    if side <= 1.0 {
        return;
    }
    let k = side / 16.0;
    let origin = rect.center() - egui::vec2(8.0 * k, 8.0 * k);
    let sw = (stroke_width * side / 16.0).max(1.0);
    let stroke = Stroke::new(sw, color);
    let pt = |x: f32, y: f32| -> Pos2 { origin + egui::vec2(x * k, y * k) };
    let seg = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([pt(a.0, a.1), pt(b.0, b.1)], stroke);
    };
    let path = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        painter.add(egui::Shape::line(v, stroke));
    };
    let circle = |cx: f32, cy: f32, r: f32| {
        painter.circle_stroke(pt(cx, cy), r * k, stroke);
    };
    let dot = |cx: f32, cy: f32, r: f32| {
        painter.circle_filled(pt(cx, cy), r * k, color);
    };
    let outline = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        painter.rect_stroke(
            Rect::from_min_max(pt(x0, y0), pt(x1, y1)),
            egui::CornerRadius::same((r * k).round().max(0.0) as u8),
            stroke,
            StrokeKind::Inside,
        );
    };

    match icon {
        Icon::ChevronLeft => path(&[(10.0, 3.2), (5.2, 8.0), (10.0, 12.8)]),
        Icon::ChevronRight => path(&[(6.0, 3.2), (10.8, 8.0), (6.0, 12.8)]),
        Icon::Folder => path(&[
            (1.8, 4.2),
            (6.2, 4.2),
            (7.6, 5.8),
            (14.2, 5.8),
            (14.2, 12.8),
            (1.8, 12.8),
            (1.8, 4.2),
        ]),
        Icon::Image => {
            outline(2.2, 3.2, 13.8, 12.8, 1.6);
            dot(5.4, 6.2, 1.0);
            path(&[
                (2.8, 12.2),
                (6.8, 8.2),
                (9.4, 10.8),
                (11.2, 8.8),
                (13.4, 11.4),
            ]);
        }
        Icon::FileText => {
            path(&[
                (3.8, 1.8),
                (9.0, 1.8),
                (12.4, 5.2),
                (12.4, 14.2),
                (3.8, 14.2),
                (3.8, 1.8),
            ]);
            path(&[(9.0, 1.8), (9.0, 5.2), (12.4, 5.2)]);
            seg((6.0, 8.4), (10.2, 8.4));
            seg((6.0, 11.0), (10.2, 11.0));
        }
        Icon::Download => {
            seg((8.0, 2.8), (8.0, 10.0));
            path(&[(4.8, 7.0), (8.0, 10.0), (11.2, 7.0)]);
            path(&[(2.8, 10.4), (2.8, 13.2), (13.2, 13.2), (13.2, 10.4)]);
        }
        Icon::Upload => {
            seg((8.0, 10.0), (8.0, 2.8));
            path(&[(4.8, 5.8), (8.0, 2.8), (11.2, 5.8)]);
            path(&[(2.8, 10.4), (2.8, 13.2), (13.2, 13.2), (13.2, 10.4)]);
        }
        Icon::Plus => {
            seg((8.0, 3.2), (8.0, 12.8));
            seg((3.2, 8.0), (12.8, 8.0));
        }
        Icon::Save => {
            path(&[
                (2.8, 2.6),
                (11.2, 2.6),
                (13.4, 4.8),
                (13.4, 13.4),
                (2.8, 13.4),
                (2.8, 2.6),
            ]);
            path(&[(5.4, 2.6), (5.4, 6.0), (10.2, 6.0), (10.2, 2.6)]);
            outline(5.2, 9.2, 11.0, 13.4, 0.8);
        }
        Icon::Trash => {
            seg((2.6, 4.4), (13.4, 4.4));
            path(&[(6.0, 4.4), (6.0, 2.8), (10.0, 2.8), (10.0, 4.4)]);
            path(&[(4.2, 4.4), (4.9, 13.4), (11.1, 13.4), (11.8, 4.4)]);
            seg((6.9, 7.0), (6.9, 11.2));
            seg((9.1, 7.0), (9.1, 11.2));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(pt(4.2, 4.2), pt(11.8, 11.8)),
                egui::CornerRadius::same((1.6 * k).round().max(1.0) as u8),
                color,
            );
        }
        Icon::Close => {
            seg((4.0, 4.0), (12.0, 12.0));
            seg((12.0, 4.0), (4.0, 12.0));
        }
        Icon::Refresh => {
            let start = -50.0_f32;
            let span = 290.0_f32;
            let steps = 28;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = (start + span * i as f32 / steps as f32).to_radians();
                    pt(8.0 + 4.8 * a.cos(), 8.0 + 4.8 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            let a_end = (start + span).to_radians();
            let end = pt(8.0 + 4.8 * a_end.cos(), 8.0 + 4.8 * a_end.sin());
            let back = a_end + std::f32::consts::FRAC_PI_2 + std::f32::consts::PI;
            for s in [-0.55_f32, 0.55_f32] {
                let ang = back + s;
                painter.line_segment(
                    [end, end + egui::vec2(ang.cos(), ang.sin()) * (2.9 * k)],
                    stroke,
                );
            }
        }
        Icon::Copy => {
            outline(5.2, 5.2, 13.2, 13.2, 1.4);
            path(&[(10.4, 2.8), (2.8, 2.8), (2.8, 10.4)]);
        }
        Icon::Print => {
            outline(2.4, 6.4, 13.6, 11.6, 1.4);
            path(&[(4.8, 6.4), (4.8, 2.6), (11.2, 2.6), (11.2, 6.4)]);
            outline(4.8, 9.2, 11.2, 13.8, 0.8);
        }
        Icon::Settings => {
            circle(8.0, 8.0, 2.7);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (a.cos(), a.sin());
                painter.line_segment(
                    [
                        pt(8.0 + 4.4 * c, 8.0 + 4.4 * s),
                        pt(8.0 + 6.3 * c, 8.0 + 6.3 * s),
                    ],
                    stroke,
                );
            }
        }
        Icon::Theme => {
            circle(8.0, 8.0, 3.0);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (a.cos(), a.sin());
                painter.line_segment(
                    [
                        pt(8.0 + 5.0 * c, 8.0 + 5.0 * s),
                        pt(8.0 + 6.6 * c, 8.0 + 6.6 * s),
                    ],
                    stroke,
                );
            }
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.0);
            seg((10.1, 10.1), (13.6, 13.6));
        }
        Icon::Text => {
            seg((3.6, 4.2), (12.4, 4.2));
            seg((8.0, 4.2), (8.0, 12.6));
            seg((5.8, 12.8), (10.2, 12.8));
        }
        Icon::Archive => {
            outline(2.4, 5.2, 13.6, 13.6, 1.4);
            seg((1.8, 2.6), (14.2, 2.6));
            seg((5.0, 2.6), (5.0, 5.2));
            seg((11.0, 2.6), (11.0, 5.2));
            seg((8.0, 8.2), (8.0, 10.8));
        }
        Icon::Extract => {
            path(&[(2.8, 8.6), (2.8, 13.4), (13.2, 13.4), (13.2, 8.6)]);
            seg((8.0, 10.4), (8.0, 2.8));
            path(&[(5.0, 5.6), (8.0, 2.8), (11.0, 5.6)]);
        }
        Icon::Scissors => {
            circle(4.0, 3.8, 1.8);
            circle(4.0, 12.2, 1.8);
            seg((5.4, 4.9), (13.4, 12.0));
            seg((5.4, 11.1), (13.4, 4.0));
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(5.2, 3.4), pt(12.2, 8.0), pt(5.2, 12.6)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Check => path(&[(3.2, 8.4), (6.6, 11.8), (12.8, 4.8)]),
        Icon::Info => {
            circle(8.0, 8.0, 5.8);
            dot(8.0, 5.1, 0.9);
            seg((8.0, 7.6), (8.0, 11.2));
        }
    }
}

/// 按标签文案推断图标（与原先 emoji 关键字表一一对应，仅换成线性图标）。
pub fn for_label(label: &str) -> Option<Icon> {
    const MAP: &[(&str, Icon)] = &[
        ("上一", Icon::ChevronLeft),
        ("下一步", Icon::ChevronRight),
        ("下一步骤", Icon::ChevronRight),
        ("返回", Icon::ChevronLeft),
        ("选择文件夹", Icon::Folder),
        ("选择图片", Icon::Image),
        ("选择文档", Icon::FileText),
        ("选择", Icon::Folder),
        ("打开", Icon::Folder),
        ("浏览", Icon::Folder),
        ("导入", Icon::Download),
        ("添加", Icon::Plus),
        ("新增", Icon::Plus),
        ("新建", Icon::Plus),
        ("保存", Icon::Save),
        ("导出", Icon::Save),
        ("另存", Icon::Save),
        ("备份", Icon::Save),
        ("删除", Icon::Trash),
        ("清空", Icon::Trash),
        ("移除", Icon::Trash),
        ("取消", Icon::Stop),
        ("停止", Icon::Stop),
        ("关闭", Icon::Close),
        ("退出", Icon::Close),
        ("刷新", Icon::Refresh),
        ("重试", Icon::Refresh),
        ("重新", Icon::Refresh),
        ("恢复", Icon::Refresh),
        ("重置", Icon::Refresh),
        ("复制", Icon::Copy),
        ("粘贴", Icon::Copy),
        ("打印", Icon::Print),
        ("上传", Icon::Upload),
        ("下载", Icon::Download),
        ("设置", Icon::Settings),
        ("配置", Icon::Settings),
        ("主题", Icon::Theme),
        ("搜索", Icon::Search),
        ("查找", Icon::Search),
        ("识别", Icon::Text),
        ("压缩", Icon::Archive),
        ("解压", Icon::Extract),
        ("合并", Icon::Plus),
        ("拆分", Icon::Scissors),
        ("旋转", Icon::Refresh),
        ("开始", Icon::Play),
        ("执行", Icon::Play),
        ("应用", Icon::Play),
        ("运行", Icon::Play),
        ("转换", Icon::Play),
        ("排版", Icon::Play),
        ("全选", Icon::Check),
        ("说明", Icon::Info),
        ("帮助", Icon::Info),
        ("关于", Icon::Info),
        ("检查更新", Icon::Download),
    ];
    for (k, v) in MAP {
        if label.contains(k) {
            return Some(*v);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_label_按关键字推断图标() {
        assert_eq!(for_label("开始转换"), Some(Icon::Play));
        assert_eq!(for_label("选择文件夹"), Some(Icon::Folder));
        assert_eq!(for_label("检查更新"), Some(Icon::Download));
        assert_eq!(for_label("批量压缩"), Some(Icon::Archive));
        assert_eq!(for_label("清空记录"), Some(Icon::Trash));
        assert_eq!(for_label("未收录按钮"), None);
    }
}
