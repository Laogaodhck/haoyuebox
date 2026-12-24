//! 顶层应用：窗口外壳、模块路由、全局提示。

use std::path::PathBuf;

use crate::state::{Module, Settings, ThemeMode};
use crate::theme::{self, Palette};
use crate::views;

/// 左侧导航项：模块、徽章字、名称、一句话说明。
const NAV: &[(Module, &str, &str, &str)] = &[
    (Module::Home, "首", "首页", "模块总览与使用声明"),
    (Module::Photo, "照", "照片工具", "AI 抠图 · 证件规格"),
    (Module::Sheet, "排", "排版工具", "模板排版 · 分页打印"),
    (Module::Batch, "批", "批量工具", "重命名 · 去水印 · 转换"),
    (Module::Docs, "文", "文档工具", "OCR · PDF · 文档打印"),
    (Module::Archive, "压", "压缩工具", "7z/ZIP 压缩解压"),
    (Module::System, "系", "系统工具", "网络 · 打印机 · 设置"),
];

/// 绘制一个导航项（整行可点，带选中底色与左侧强调条）；折叠时只留居中徽章。
fn nav_item(
    ui: &mut egui::Ui,
    p: &Palette,
    active: bool,
    collapsed: bool,
    badge: &str,
    name: &str,
    desc: &str,
) -> egui::Response {
    let height = if collapsed { 40.0 } else { 46.0 };
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    let bg = if active {
        p.accent_soft
    } else if resp.hovered() {
        p.hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect(
        rect,
        egui::CornerRadius::same(10),
        bg,
        egui::Stroke::new(
            1.0_f32,
            if active {
                p.accent
            } else {
                egui::Color32::TRANSPARENT
            },
        ),
        egui::StrokeKind::Inside,
    );
    let badge_size = if collapsed { 28.0 } else { 26.0 };
    let badge_rect = if collapsed {
        egui::Rect::from_center_size(rect.center(), egui::vec2(badge_size, badge_size))
    } else {
        egui::Rect::from_min_size(
            rect.min + egui::vec2(14.0, (rect.height() - badge_size) / 2.0),
            egui::vec2(badge_size, badge_size),
        )
    };
    painter.rect_filled(
        badge_rect,
        egui::CornerRadius::same(8),
        if active { p.accent } else { p.card },
    );
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        badge,
        egui::FontId::proportional(theme::fs::LABEL),
        if active {
            egui::Color32::WHITE
        } else {
            p.text_dim
        },
    );
    if collapsed {
        return resp
            .on_hover_text(format!("{name} · {desc}"))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if active {
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(4.0, 11.0),
            egui::vec2(3.0, rect.height() - 22.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(2), p.accent);
    }
    painter.text(
        egui::pos2(badge_rect.right() + 10.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(theme::fs::LABEL),
        p.text,
    );
    painter.text(
        egui::pos2(badge_rect.right() + 10.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        desc,
        egui::FontId::proportional(theme::fs::TINY),
        p.text_dim,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 全局提示条（对应网页版 toast）。
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Ok,
    Err,
}

impl Toast {
    fn new() -> Self {
        Self {
            text: String::new(),
            kind: ToastKind::Info,
            until: 0.0,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, kind: ToastKind, text: impl Into<String>) {
        self.text = text.into();
        self.kind = kind;
        self.until = ctx.input(|i| i.time) + 3.2;
    }

    fn visible(&self, now: f64) -> bool {
        !self.text.is_empty() && now < self.until
    }
}

pub struct HaoyueApp {
    pub settings: Settings,
    pub module: Module,
    pub palette: Palette,
    pub toast: Toast,
    pub home: views::home::HomeView,
    pub photo: views::photo::PhotoView,
    pub sheet: views::sheet::SheetView,
    pub batch: views::batch::BatchView,
    pub docs: views::docs::DocsView,
    pub archive: views::archive::ArchiveView,
    pub system: views::system::SystemView,
    /// 上一帧侧栏矩形：折叠态下用于判断指针是否移入以临时展开。
    nav_rect: Option<egui::Rect>,
    /// 首帧是否已完成「窗口不超出屏幕」的自适应。
    startup_sized: bool,
    /// 运行中显示器分辨率 / DPI 变化后，是否需要重新把窗口收回屏幕。
    refit_window: bool,
    /// 上次记录的显示器逻辑分辨率（物理像素 / 系统缩放，不含应用缩放）。
    monitor_logical: Option<[f32; 2]>,
    /// 最近一次拖动参数栏宽度的时间（用于防抖落盘）。
    pane_changed_at: f64,
    /// 当前实际使用的主题是否为深色（跟随系统时由系统决定）。
    current_dark: bool,
    /// 跟随系统主题的下次轮询时间。
    theme_poll_at: f64,
    /// 窗口状态的下次轮询时间。
    win_poll_at: f64,
    /// 窗口状态变化后的防抖落盘时间。
    win_changed_at: f64,
}

impl HaoyueApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        let dark = theme::resolve_dark(settings.theme);
        let palette = if dark { theme::DARK } else { theme::LIGHT };
        theme::apply(&cc.egui_ctx, dark);
        if !settings.ui_scale_auto {
            cc.egui_ctx
                .set_zoom_factor(settings.ui_scale.clamp(0.8, 1.4));
        }
        crate::diag::log(
            "start",
            &format!("Rust 桌面端启动 v{}", env!("CARGO_PKG_VERSION")),
        );
        // 支持用环境变量指定启动模块（便于自动化截图与冒烟测试）
        let start = if settings.start_home {
            Module::Home
        } else {
            settings.start_module
        };
        let module = std::env::var("HAOYUE_MODULE")
            .ok()
            .and_then(|k| match k.trim().to_ascii_lowercase().as_str() {
                "home" => Some(Module::Home),
                "photo" => Some(Module::Photo),
                "sheet" => Some(Module::Sheet),
                "batch" => Some(Module::Batch),
                "docs" => Some(Module::Docs),
                "archive" => Some(Module::Archive),
                "system" => Some(Module::System),
                _ => None,
            })
            .unwrap_or(start);
        let mut app = Self {
            settings,
            module,
            palette,
            toast: Toast::new(),
            home: Default::default(),
            photo: Default::default(),
            sheet: Default::default(),
            batch: Default::default(),
            docs: Default::default(),
            archive: Default::default(),
            system: Default::default(),
            nav_rect: None,
            startup_sized: false,
            refit_window: false,
            monitor_logical: None,
            pane_changed_at: 0.0,
            current_dark: dark,
            theme_poll_at: 0.0,
            win_poll_at: 1.2,
            win_changed_at: 0.0,
        };
        // 恢复上次拖好的参数栏宽度（0 表示用各视图默认值）
        if app.settings.pane_width > 0.0 {
            let w = app.settings.pane_width;
            app.photo.pane_width = w;
            app.sheet.pane_width = w;
            app.batch.pane_width = w;
            app.archive.pane_width = w;
            app.docs.pane_width = w;
            app.system.pane_width = w;
        }
        // 恢复照片工具上次使用的规格 / 底色 / 导出格式 / 打印机
        app.photo.apply_settings(&app.settings);
        app
    }

    /// 当前模块参数栏宽度。
    fn current_pane(&self) -> f32 {
        match self.module {
            Module::Photo => self.photo.pane_width,
            Module::Sheet => self.sheet.pane_width,
            Module::Batch => self.batch.pane_width,
            Module::Archive => self.archive.pane_width,
            Module::Docs => self.docs.pane_width,
            Module::System => self.system.pane_width,
            _ => self.settings.pane_width,
        }
    }

    /// 把其它模块的参数栏同步为最新宽度（切换模块时保持一致）。
    fn sync_pane(&mut self, width: f32) {
        if width <= 0.0 {
            return;
        }
        self.photo.pane_width = width;
        self.sheet.pane_width = width;
        self.batch.pane_width = width;
        self.archive.pane_width = width;
        self.docs.pane_width = width;
        self.system.pane_width = width;
    }

    /// 按主题模式立即应用外观（跟随系统时解析为实际深/浅色）。
    fn apply_theme(&mut self, ctx: &egui::Context, theme: ThemeMode) {
        let dark = theme::resolve_dark(theme);
        self.current_dark = dark;
        self.palette = if dark { theme::DARK } else { theme::LIGHT };
        theme::apply(ctx, dark);
    }

    pub fn switch_theme(&mut self, ctx: &egui::Context, theme: ThemeMode) {
        self.settings.theme = theme;
        self.settings.save();
        self.apply_theme(ctx, theme);
    }

    /// 视口自适应：按显示器逻辑分辨率自动选择界面缩放；启动或分辨率变化时把窗口收进屏幕。
    fn adapt_viewport(&mut self, ctx: &egui::Context) {
        let zoom_now = ctx.zoom_factor();
        let Some(mon) = ctx.input(|i| i.viewport().monitor_size) else {
            self.startup_sized = true;
            self.refit_window = false;
            return;
        };
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // mon 是当前缩放下的 egui 点；乘回 zoom 得到与系统缩放/应用缩放无关的逻辑分辨率
        let logical = [mon.x * zoom_now, mon.y * zoom_now];
        let target = if self.settings.ui_scale_auto {
            crate::responsive::auto_zoom(logical[0], logical[1])
        } else {
            self.settings.ui_scale.clamp(0.8, 1.4)
        };
        if (zoom_now - target).abs() > 0.005 {
            ctx.set_zoom_factor(target);
            ctx.request_repaint();
            // 等新缩放生效后再按新的 egui 点适配布局与窗口尺寸
            return;
        }

        let changed_monitor = match self.monitor_logical {
            Some(prev) => (prev[0] - logical[0]).abs() > 2.0 || (prev[1] - logical[1]).abs() > 2.0,
            None => true,
        };
        if changed_monitor {
            self.monitor_logical = Some(logical);
            if self.startup_sized {
                self.refit_window = true;
            }
        }
        if maximized {
            self.startup_sized = true;
            self.refit_window = false;
            return;
        }
        if self.startup_sized && !self.refit_window {
            return;
        }

        let inner_now = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        let desired = if !self.startup_sized {
            // 首次启动：优先恢复上次逻辑尺寸；无记录时按屏幕比例给默认尺寸
            match self.settings.window_size {
                Some([w, h]) => egui::vec2(w / zoom_now, h / zoom_now),
                None => crate::responsive::default_window_size(mon),
            }
        } else {
            // 运行中分辨率变化：以当前尺寸为基准，只做上限收缩
            inner_now.unwrap_or_else(|| crate::responsive::default_window_size(mon))
        };
        let fit = crate::responsive::fit_window_size(desired, mon);
        if let Some(cur) = inner_now {
            if (cur.x - fit.x).abs() > 1.0 || (cur.y - fit.y).abs() > 1.0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(fit));
            }
        }
        self.startup_sized = true;
        self.refit_window = false;
    }

    /// 左侧主导航：可折叠为仅徽章的窄条，鼠标移入时临时展开；
    /// 窄窗口（compact）自动折叠且不响应悬停展开，避免挤占内容区。
    fn side_nav(&mut self, ctx: &egui::Context, layout: crate::responsive::Layout) {
        let p = self.palette;
        let base_collapsed = layout.nav_collapsed(self.settings.nav_collapsed);
        let hovering = if layout.compact {
            false
        } else {
            match self.nav_rect {
                Some(r) => ctx.input(|i| {
                    i.pointer
                        .hover_pos()
                        .map(|pos| r.contains(pos))
                        .unwrap_or(false)
                }),
                None => false,
            }
        };
        // 折叠态下悬停临时展开，移出后自动收起
        let collapsed = base_collapsed && !hovering;
        let width = layout.nav_width(collapsed);
        let resp = egui::SidePanel::left("nav")
            .exact_width(width)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(
                        if collapsed { 6 } else { 12 },
                        if layout.short { 8 } else { 14 },
                    ))
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                if collapsed {
                    ui.add_space(2.0);
                } else {
                    ui.label(
                        egui::RichText::new("功能模块")
                            .size(theme::fs::SMALL)
                            .color(p.text_dim),
                    );
                    ui.add_space(6.0);
                }
                for (m, badge, name, desc) in NAV {
                    if nav_item(ui, &p, self.module == *m, collapsed, badge, name, desc).clicked() {
                        self.module = *m;
                        self.settings.start_module = *m;
                        self.settings.save();
                    }
                    ui.add_space(4.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(2.0);
                    if !collapsed {
                        ui.label(
                            egui::RichText::new("纯本地处理 · 不联网")
                                .size(theme::fs::TINY)
                                .color(p.text_dim),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(theme::fs::TINY)
                            .color(p.text_dim),
                    );
                });
            });
        self.nav_rect = Some(resp.response.rect);
    }

    /// 顶部条：品牌 + 当前模块 + 主题切换（窄窗隐藏副标题与署名）。
    fn top_bar(&mut self, ctx: &egui::Context, layout: crate::responsive::Layout) {
        let p = self.palette;
        let current = NAV
            .iter()
            .find(|(m, ..)| *m == self.module)
            .map(|(_, _, name, _)| *name)
            .unwrap_or("首页");
        egui::TopBottomPanel::top("topbar")
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(layout.topbar_margin())
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let collapsed_view = layout.compact || self.settings.nav_collapsed;
                    let collapse_label = if collapsed_view { "»" } else { "«" };
                    let tip = if layout.compact {
                        "窗口较窄时自动折叠功能模块栏（加宽窗口后恢复）"
                    } else if self.settings.nav_collapsed {
                        "展开功能模块栏"
                    } else {
                        "折叠功能模块栏"
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(collapse_label)
                                    .size(15.0)
                                    .color(p.text_dim),
                            )
                            .frame(false),
                        )
                        .on_hover_text(tip)
                        .clicked()
                        && !layout.compact
                    {
                        self.settings.nav_collapsed = !self.settings.nav_collapsed;
                        self.settings.save();
                    }
                    ui.add_space(2.0);
                    let (logo, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    ui.painter().rect_filled(logo, 8.0, p.accent);
                    ui.painter().text(
                        logo.center(),
                        egui::Align2::CENTER_CENTER,
                        "浩",
                        egui::FontId::proportional(14.0),
                        egui::Color32::WHITE,
                    );
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("浩玥工具箱")
                                .size(theme::fs::SECTION)
                                .strong()
                                .color(p.text),
                        );
                        if layout.show_topbar_subtitle() {
                            ui.label(
                                egui::RichText::new("照片 · 排版 · 文档 · 压缩 · 本地离线")
                                    .size(theme::fs::TINY)
                                    .color(p.text_dim),
                            );
                        }
                    });
                    ui.add_space(10.0);
                    views::chip(ui, &p, current, p.accent);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let dark = self.current_dark;
                        let label = if dark { "浅色" } else { "深色" };
                        if views::icon_button_with(ui, &p, views::icons::Icon::Theme, label)
                            .on_hover_text("切换深色 / 浅色主题")
                            .clicked()
                        {
                            let next = if dark {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            self.switch_theme(ctx, next);
                        }
                        if layout.show_topbar_credit() {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("老高 · QQ 846193")
                                    .size(theme::fs::SMALL)
                                    .color(p.text_dim),
                            );
                        }
                    });
                });
            });
    }

    /// 窗口级拖放：松手后按当前模块分派文件，并给出统一提示。
    fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        ctx.request_repaint();
        let msg = match self.module {
            Module::Photo => {
                if self.photo.handle_dropped(&dropped, &mut self.toast, ctx) {
                    Some("已导入照片".to_owned())
                } else {
                    Some("请拖入图片文件（JPG / PNG / WebP / BMP）".to_owned())
                }
            }
            Module::Sheet => {
                let n = self.sheet.handle_dropped(&dropped);
                if n > 0 {
                    Some(format!("已导入 {n} 张照片"))
                } else {
                    Some("请拖入图片文件".to_owned())
                }
            }
            Module::Batch => self
                .batch
                .handle_dropped(&dropped, ctx)
                .or_else(|| Some("当前页面不接受拖放".to_owned())),
            Module::Docs => self
                .docs
                .handle_dropped(&dropped, ctx)
                .or_else(|| Some("拖入的文件与当前功能不匹配".to_owned())),
            Module::Archive => self
                .archive
                .handle_dropped(&dropped)
                .or_else(|| Some("当前页面不接受拖放".to_owned())),
            _ => Some("请先在左侧选择照片 / 排版 / 批量 / 文档 / 压缩模块再拖入文件".to_owned()),
        };
        if let Some(text) = msg {
            self.toast.show(ctx, ToastKind::Info, text);
        }
    }

    /// 拖动文件悬停在窗口上时的松手提示层。
    fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let p = self.palette;
        egui::Area::new("drop-overlay".into())
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(egui::Stroke::new(2.0_f32, p.accent))
                    .corner_radius(egui::CornerRadius::same(theme::radius::LG))
                    .inner_margin(egui::Margin::symmetric(26, 16))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("松开鼠标导入文件")
                                    .size(theme::fs::TITLE)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(
                                egui::RichText::new("文件将加入当前模块的对应列表")
                                    .size(theme::fs::SMALL)
                                    .color(p.text_dim),
                            );
                        });
                    });
            });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if !self.toast.visible(now) {
            return;
        }
        let p = self.palette;
        let color = match self.toast.kind {
            ToastKind::Ok => p.green,
            ToastKind::Err => p.danger,
            ToastKind::Info => p.accent,
        };
        egui::Area::new("toast".into())
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -28.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(egui::Stroke::new(1.0_f32, color))
                    .corner_radius(egui::CornerRadius::same(theme::radius::LG))
                    .inner_margin(egui::Margin::symmetric(16, 9))
                    .show(ui, |ui| {
                        let icon = match self.toast.kind {
                            ToastKind::Ok => views::icons::Icon::Check,
                            ToastKind::Err => views::icons::Icon::Close,
                            ToastKind::Info => views::icons::Icon::Info,
                        };
                        ui.horizontal(|ui| {
                            ui.add_space(2.0);
                            views::inline_icon(ui, icon, color);
                            ui.label(
                                egui::RichText::new(&self.toast.text)
                                    .size(theme::fs::BODY)
                                    .color(p.text),
                            );
                        });
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
}

impl eframe::App for HaoyueApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.adapt_viewport(ctx);
        let layout = crate::responsive::Layout::current(ctx);
        let now = ctx.input(|i| i.time);
        // 跟随系统主题：定时轮询 Windows 个性化设置
        if self.settings.theme == ThemeMode::FollowSystem {
            if now >= self.theme_poll_at {
                self.theme_poll_at = now + 1.5;
                let dark = theme::resolve_dark(ThemeMode::FollowSystem);
                if dark != self.current_dark {
                    self.current_dark = dark;
                    self.palette = if dark { theme::DARK } else { theme::LIGHT };
                    theme::apply(ctx, dark);
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(1600));
        }
        // 窗口尺寸/位置记忆（防抖落盘；保存为与界面缩放无关的窗口逻辑点）
        if now >= self.win_poll_at {
            self.win_poll_at = now + 0.75;
            let (inner, outer, maximized) = ctx.input(|i| {
                let vp = i.viewport();
                (vp.inner_rect, vp.outer_rect, vp.maximized.unwrap_or(false))
            });
            let zoom = ctx.zoom_factor();
            let mut changed = false;
            if maximized != self.settings.window_maximized {
                self.settings.window_maximized = maximized;
                changed = true;
            }
            if !maximized && self.startup_sized {
                if let Some(rect) = inner {
                    let w = (rect.width() * zoom).round();
                    let h = (rect.height() * zoom).round();
                    if w >= 400.0 && h >= 300.0 {
                        let differs = match self.settings.window_size {
                            Some([ow, oh]) => (ow - w).abs() > 1.0 || (oh - h).abs() > 1.0,
                            None => true,
                        };
                        if differs {
                            self.settings.window_size = Some([w, h]);
                            changed = true;
                        }
                    }
                }
                if let Some(rect) = outer {
                    let x = (rect.min.x * zoom).round();
                    let y = (rect.min.y * zoom).round();
                    if (-10000.0..=20000.0).contains(&x) && (-10000.0..=20000.0).contains(&y) {
                        let differs = match self.settings.window_pos {
                            Some([ox, oy]) => (ox - x).abs() > 1.0 || (oy - y).abs() > 1.0,
                            None => true,
                        };
                        if differs {
                            self.settings.window_pos = Some([x, y]);
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                self.win_changed_at = now;
            }
            if self.win_changed_at > 0.0 && now - self.win_changed_at > 0.8 {
                self.win_changed_at = 0.0;
                self.settings.save();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(750));
        }
        self.top_bar(ctx, layout);
        self.side_nav(ctx, layout);
        self.handle_drops(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.palette.bg)
                    .inner_margin(layout.central_margin()),
            )
            .show(ctx, |ui| {
                let p = self.palette;
                match self.module {
                    Module::Home => self.home.ui(ui, &p, &mut self.module),
                    Module::Photo => {
                        self.photo
                            .ui(ui, &p, &mut self.toast, ctx, &mut self.settings)
                    }
                    Module::Sheet => {
                        let want = self.sheet.ui(ui, &p, &mut self.toast, ctx);
                        if want {
                            match self.photo.finished_photo() {
                                Some((name, img)) => {
                                    self.sheet.add_external_image(name, img);
                                    self.toast
                                        .show(ctx, ToastKind::Ok, "已把照片模块成品加入排版");
                                }
                                None => {
                                    self.toast.show(
                                        ctx,
                                        ToastKind::Info,
                                        "请先在「照片」模块生成一张成品",
                                    );
                                }
                            }
                        }
                    }
                    Module::Batch => self.batch.ui(ui, &p, &mut self.toast, ctx),
                    Module::Docs => self.docs.ui(ui, &p, &mut self.toast, ctx),
                    Module::Archive => self.archive.ui(ui, &p, &mut self.toast, ctx),
                    Module::System => {
                        if let Some(theme) =
                            self.system
                                .ui(ui, &p, &mut self.toast, ctx, &mut self.settings)
                        {
                            self.switch_theme(ctx, theme);
                        }
                    }
                }
            });

        if self.module != self.settings.start_module {
            self.settings.start_module = self.module;
            self.settings.save();
        }

        // 参数栏宽度变化 0.45s 后落盘（拖动过程中不写配置）
        let pane = self.current_pane();
        if pane > 0.0 && (pane - self.settings.pane_width).abs() > 0.5 {
            let now = ctx.input(|i| i.time);
            if self.pane_changed_at == 0.0 {
                self.pane_changed_at = now;
            }
            if now - self.pane_changed_at > 0.45 {
                self.settings.pane_width = pane;
                self.settings.save();
                self.pane_changed_at = 0.0;
            } else {
                self.pane_changed_at = now;
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        } else if self.pane_changed_at != 0.0 {
            self.pane_changed_at = 0.0;
            self.sync_pane(pane);
        }
        self.drop_overlay(ctx);
        self.toast(ctx);
    }
}
