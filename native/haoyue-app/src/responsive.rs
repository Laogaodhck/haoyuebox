//! 界面自适应：按显示器分辨率 / DPI 自动缩放，并按窗口尺寸调整布局密度。

use crate::state::Settings;

/// 布局断点与边距（基于 egui 点，已包含系统 DPI 与应用缩放）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// 窄窗口：侧栏强制折叠、缩小边距（< 1180）。
    pub compact: bool,
    /// 极窄窗口：进一步缩小边距并隐藏顶部次要文字（< 960）。
    pub tight: bool,
    /// 矮窗口：压缩纵向留白（< 700）。
    pub short: bool,
}

impl Layout {
    pub fn from_size(size: egui::Vec2) -> Self {
        let width = size.x.max(0.0);
        let height = size.y.max(0.0);
        Self {
            width,
            height,
            compact: width < 1180.0,
            tight: width < 960.0,
            short: height < 700.0,
        }
    }

    pub fn current(ctx: &egui::Context) -> Self {
        Self::from_size(ctx.screen_rect().size())
    }

    /// 侧栏是否折叠（窄窗自动折叠，优先保证内容区宽度）。
    pub fn nav_collapsed(&self, pref: bool) -> bool {
        pref || self.compact || self.tight
    }

    pub fn nav_width(&self, collapsed: bool) -> f32 {
        if collapsed {
            62.0
        } else {
            206.0
        }
    }

    pub fn topbar_margin(&self) -> egui::Margin {
        if self.tight || self.short {
            egui::Margin::symmetric(12, 7)
        } else {
            egui::Margin::symmetric(18, 10)
        }
    }

    pub fn central_margin(&self) -> egui::Margin {
        if self.tight || self.short {
            egui::Margin::symmetric(12, 10)
        } else if self.compact {
            egui::Margin::symmetric(16, 12)
        } else {
            egui::Margin::symmetric(20, 16)
        }
    }

    pub fn show_topbar_subtitle(&self) -> bool {
        self.width >= 1020.0
    }

    pub fn show_topbar_credit(&self) -> bool {
        self.width >= 1120.0
    }
}

/// 自动缩放：以 1920×1080 逻辑分辨率为 1.0；小屏略缩、高分屏按比例放大（0.9–1.4）。
///
/// 逻辑分辨率 = 物理分辨率 / Windows 显示缩放，不含应用自身的 zoom_factor。
pub fn auto_zoom(logical_w: f32, logical_h: f32) -> f32 {
    if !logical_w.is_finite() || !logical_h.is_finite() || logical_w <= 1.0 || logical_h <= 1.0 {
        return 1.0;
    }
    let s = (logical_w / 1920.0).min(logical_h / 1080.0);
    let z = if s <= 0.8 {
        0.9
    } else if s <= 1.0 {
        0.9 + (s - 0.8) * 0.5
    } else if s <= 1.8 {
        1.0 + (s - 1.0) * 0.5
    } else {
        1.4
    };
    ((z * 20.0).round() / 20.0).clamp(0.8, 1.4)
}

/// 从当前视口计算显示器逻辑分辨率并返回自动缩放；拿不到显示器信息时返回 None。
pub fn auto_zoom_for_ctx(ctx: &egui::Context) -> Option<f32> {
    let zoom = ctx.zoom_factor();
    ctx.input(|i| i.viewport().monitor_size)
        .map(|m| auto_zoom(m.x * zoom, m.y * zoom))
}

/// 按设置应用界面缩放（自动模式下未拿到显示器信息时保持当前值）。
pub fn apply_zoom(ctx: &egui::Context, settings: &Settings) {
    let target = if settings.ui_scale_auto {
        match auto_zoom_for_ctx(ctx) {
            Some(z) => z,
            None => return,
        }
    } else {
        settings.ui_scale.clamp(0.8, 1.4)
    };
    if (ctx.zoom_factor() - target).abs() > 0.005 {
        ctx.set_zoom_factor(target);
    }
}

/// 启动窗口大小：按显示器可用区域的比例给出目标尺寸，并保证不超出屏幕。
pub fn default_window_size(monitor: egui::Vec2) -> egui::Vec2 {
    let want = egui::vec2(
        (monitor.x * 0.74).clamp(1000.0, 1460.0),
        (monitor.y * 0.82).clamp(640.0, 940.0),
    );
    fit_window_size(want, monitor)
}

/// 将期望窗口尺寸限制在显示器范围内（预留标题栏 / 任务栏边距）。
pub fn fit_window_size(desired: egui::Vec2, monitor: egui::Vec2) -> egui::Vec2 {
    if monitor.x <= 1.0 || monitor.y <= 1.0 {
        return desired;
    }
    let max_w = (monitor.x - 48.0).max(360.0);
    let max_h = (monitor.y - 80.0).max(260.0);
    egui::vec2(desired.x.clamp(0.0, max_w), desired.y.clamp(0.0, max_h))
}

/// 参数栏实际宽度：宽屏保留用户宽度，窄窗按比例收缩，给工作区留出空间。
pub fn effective_pane_width(stored: f32, row_width: f32) -> f32 {
    let row = row_width.max(0.0);
    let default = if row < 760.0 {
        288.0
    } else if row < 900.0 {
        312.0
    } else {
        340.0
    };
    let base = if stored <= 0.0 { default } else { stored };
    if row <= 1.0 {
        return base.clamp(216.0, 520.0);
    }
    let (min_w, max_w) = pane_drag_bounds(row);
    base.clamp(min_w, max_w)
}

/// 参数栏宽度上下限（相对整行宽度，至少保留一半多给工作区）。
pub fn pane_drag_bounds(row_width: f32) -> (f32, f32) {
    let row = row_width.max(0.0);
    let min_w = 216.0_f32.min(row * 0.40);
    let max_w = (row * 0.46).clamp(min_w, 520.0);
    (min_w, max_w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 自动缩放按逻辑分辨率分档() {
        // 小屏（1366×768 / 1280×720）缩小到 0.9
        assert_eq!(auto_zoom(1366.0, 768.0), 0.9);
        assert_eq!(auto_zoom(1280.0, 720.0), 0.9);
        // 1080p 基准 1.0
        assert_eq!(auto_zoom(1920.0, 1080.0), 1.0);
        // 2K / 4K 逐级放大，封顶 1.4
        assert_eq!(auto_zoom(2560.0, 1440.0), 1.15);
        assert_eq!(auto_zoom(3840.0, 2160.0), 1.4);
        // 4K 150% 缩放后的逻辑分辨率 2560×1440
        assert_eq!(auto_zoom(2560.0, 1440.0), 1.15);
        // 非法输入回退 1.0
        assert_eq!(auto_zoom(0.0, 0.0), 1.0);
        assert_eq!(auto_zoom(f32::NAN, 1080.0), 1.0);
    }

    #[test]
    fn 参数栏宽度按可用宽度收缩() {
        // 宽屏保留用户拖拽宽度
        assert_eq!(effective_pane_width(340.0, 1000.0), 340.0);
        // 窄窗把过宽的参数栏压到上限 46%
        assert!((effective_pane_width(500.0, 700.0) - 322.0).abs() < 0.01);
        // 默认宽度在窄屏切换为紧凑默认值
        assert_eq!(effective_pane_width(0.0, 720.0), 288.0);
        assert_eq!(effective_pane_width(0.0, 1000.0), 340.0);
        // 下限保护
        let (lo, hi) = pane_drag_bounds(500.0);
        assert_eq!(lo, 200.0);
        assert_eq!(hi, 230.0);
    }

    #[test]
    fn 布局断点判定与窗口尺寸适配() {
        let wide = Layout::from_size(egui::vec2(1400.0, 900.0));
        assert!(!wide.compact && !wide.tight && !wide.short);
        assert!(!wide.nav_collapsed(false));
        assert!(wide.show_topbar_subtitle());
        assert!(wide.show_topbar_credit());

        let compact = Layout::from_size(egui::vec2(1050.0, 700.0));
        assert!(compact.compact && !compact.tight && !compact.short);
        assert!(compact.nav_collapsed(false));
        assert!(compact.show_topbar_subtitle());
        assert!(!compact.show_topbar_credit());

        let tight = Layout::from_size(egui::vec2(850.0, 600.0));
        assert!(tight.compact && tight.tight && tight.short);
        assert!(!tight.show_topbar_subtitle());

        // 窗口尺寸不会超过显示器可用范围
        let fit = fit_window_size(egui::vec2(1400.0, 950.0), egui::vec2(1280.0, 720.0));
        assert_eq!(fit, egui::vec2(1232.0, 640.0));
        // 1080p 默认窗口约 1421×886，不超过 1920×1080
        let def = default_window_size(egui::vec2(1920.0, 1080.0));
        assert_eq!(def, egui::vec2(1420.8, 885.6));
    }
}
