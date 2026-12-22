//! 主题与字体：暗/浅色配色、中文字体加载、窗口图标。

use std::sync::Arc;

/// 字号层级：全应用统一取值，避免各页面各自硬编码。
pub mod fs {
    /// 极小字（版本号、脚注）
    #[allow(dead_code)]
    pub const TINY: f32 = 10.5;
    /// 辅助文字（说明、提示）
    pub const SMALL: f32 = 11.5;
    /// 正文
    pub const BODY: f32 = 12.5;
    /// 表单标签、正文强调
    pub const LABEL: f32 = 13.0;
    /// 区块标题
    pub const SECTION: f32 = 14.0;
    /// 页面标题
    pub const TITLE: f32 = 18.0;
    /// 首页大标题
    pub const HERO: f32 = 24.0;
}

/// 圆角层级。
pub mod radius {
    /// 小圆角：标签、输入框
    pub const SM: u8 = 8;
    /// 中圆角：按钮、徽章
    pub const MD: u8 = 9;
    /// 大圆角：卡片
    pub const LG: u8 = 12;
    /// 超大圆角：面板、海报区
    #[allow(dead_code)]
    pub const XL: u8 = 14;
}

/// 一套完整配色（对应 CSS 变量）。
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: egui::Color32,
    pub panel: egui::Color32,
    pub card: egui::Color32,
    pub hover: egui::Color32,
    pub canvas: egui::Color32,
    pub border: egui::Color32,
    pub text: egui::Color32,
    pub text_dim: egui::Color32,
    pub accent: egui::Color32,
    pub accent_soft: egui::Color32,
    pub green: egui::Color32,
    pub danger: egui::Color32,
    pub warn: egui::Color32,
}

impl Palette {
    /// 分隔线颜色：比边框更淡，用于卡片内部细分。
    pub fn line(&self) -> egui::Color32 {
        self.border.gamma_multiply(0.7)
    }

    /// 强调色上的文字颜色。
    pub fn on_accent(&self) -> egui::Color32 {
        egui::Color32::WHITE
    }
}

pub const DARK: Palette = Palette {
    bg: egui::Color32::from_rgb(0x12, 0x15, 0x1c),
    panel: egui::Color32::from_rgb(0x1a, 0x1e, 0x27),
    card: egui::Color32::from_rgb(0x22, 0x27, 0x35),
    hover: egui::Color32::from_rgb(0x1d, 0x24, 0x32),
    canvas: egui::Color32::from_rgb(0x0d, 0x0f, 0x14),
    border: egui::Color32::from_rgb(0x2e, 0x35, 0x45),
    text: egui::Color32::from_rgb(0xe8, 0xeb, 0xf2),
    text_dim: egui::Color32::from_rgb(0x8a, 0x93, 0xa6),
    accent: egui::Color32::from_rgb(0x3d, 0x7a, 0xe8),
    accent_soft: egui::Color32::from_rgb(0x1d, 0x2a, 0x42),
    green: egui::Color32::from_rgb(0x35, 0xc4, 0x8d),
    danger: egui::Color32::from_rgb(0xff, 0x5a, 0x5a),
    warn: egui::Color32::from_rgb(0xf5, 0xb9, 0x42),
};

pub const LIGHT: Palette = Palette {
    bg: egui::Color32::from_rgb(0xf2, 0xf4, 0xf8),
    panel: egui::Color32::from_rgb(0xff, 0xff, 0xff),
    card: egui::Color32::from_rgb(0xff, 0xff, 0xff),
    hover: egui::Color32::from_rgb(0xee, 0xf1, 0xf6),
    canvas: egui::Color32::from_rgb(0xe6, 0xe9, 0xf0),
    border: egui::Color32::from_rgb(0xd8, 0xde, 0xe9),
    text: egui::Color32::from_rgb(0x23, 0x28, 0x33),
    text_dim: egui::Color32::from_rgb(0x67, 0x70, 0x8a),
    accent: egui::Color32::from_rgb(0x2f, 0x6f, 0xe8),
    accent_soft: egui::Color32::from_rgb(0xe3, 0xec, 0xff),
    green: egui::Color32::from_rgb(0x14, 0x93, 0x67),
    danger: egui::Color32::from_rgb(0xd8, 0x4a, 0x4a),
    warn: egui::Color32::from_rgb(0xd9, 0x77, 0x06),
};

/// 中文字体候选（按优先级）：Windows 10/11 内置，无需随包分发即可显示中文。
const FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
    r"C:\Windows\Fonts\Deng.ttf",
];

fn load_cjk_font() -> Option<(String, Vec<u8>)> {
    for path in FONT_CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) {
            let name = std::path::Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "cjk".to_owned());
            return Some((name, bytes));
        }
    }
    None
}

/// 解析主题模式对应的实际深/浅色（跟随系统时读取 Windows 个性化设置）。
pub fn resolve_dark(mode: crate::state::ThemeMode) -> bool {
    match mode {
        crate::state::ThemeMode::Dark => true,
        crate::state::ThemeMode::Light => false,
        crate::state::ThemeMode::FollowSystem => crate::sysutil::system_is_dark().unwrap_or(true),
    }
}

/// 应用主题：装载中文字体并设置暗/浅色视觉。
pub fn apply(ctx: &egui::Context, dark: bool) {
    install_fonts(ctx);
    // 先固定主题偏好：否则 egui 会跟随系统主题，把自定义配色写进另一个主题槽位，
    // 导致页面底色是深色、而输入框/按钮仍用浅色默认视觉（白底）。
    ctx.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let p = if dark { DARK } else { LIGHT };
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.canvas;
    visuals.faint_bg_color = p.hover;
    visuals.code_bg_color = p.card;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.selection.bg_fill = p.accent.gamma_multiply(0.35);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    // 输入框占位提示（hint_text）取 weak_text_color；默认会拿 override_text_color 本身
    // 当作弱化色，导致密码框「留空不加密」和正文一样亮、像已填值。
    visuals.weak_text_color = Some(p.text_dim);
    visuals.disabled_alpha = 0.68;

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text_dim);
    // 普通按钮：静止时透明（只留描边），悬停时亮一档，按下转强调色底——层级平缓，无突兀色块
    w.inactive.bg_fill = p.border;
    w.inactive.weak_bg_fill = p.hover;
    w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.hovered.bg_fill = p.accent;
    w.hovered.weak_bg_fill = p.border;
    w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent.gamma_multiply(0.75));
    w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.active.bg_fill = p.accent;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    w.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    w.open.bg_fill = p.hover;
    w.open.bg_stroke = egui::Stroke::new(1.0_f32, p.border);

    // 控件圆角统一，浮层加柔和投影，避免「全直角 + 硬边」的廉价感
    let r = egui::CornerRadius::same(radius::MD);
    w.noninteractive.corner_radius = r;
    w.inactive.corner_radius = r;
    w.hovered.corner_radius = r;
    w.active.corner_radius = r;
    w.open.corner_radius = r;
    visuals.window_corner_radius = egui::CornerRadius::same(radius::LG);
    visuals.menu_corner_radius = egui::CornerRadius::same(radius::MD);
    let shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 90 } else { 28 }),
    };
    visuals.window_shadow = shadow;
    visuals.popup_shadow = shadow;

    ctx.set_visuals(visuals);

    // 间距与圆角对两套主题都生效，避免切换后节奏不一致
    ctx.all_styles_mut(|style| {
        // 统一视觉节奏：块间距略大、按钮内边距更舒展、交互高度对齐
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.slider_width = 130.0;
        style.spacing.indent = 18.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = false;
        // 滚动条手柄默认取正文字色，浅色主题下会变成一条突兀的深色竖条；
        // 改用控件底/边框色，深浅主题下都保持低存在感（悬停/拖动仍会高亮）。
        style.spacing.scroll.foreground_color = false;
        style.visuals.window_corner_radius = egui::CornerRadius::same(radius::LG);
    });

    // 让 Windows 标题栏跟随主题（暗色主题下不再是刺眼的白色标题栏）
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    }));
}

fn install_fonts(ctx: &egui::Context) {
    let Some((name, bytes)) = load_cjk_font() else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
    // 中文字体排到首位：中文优先用它，缺字回退 egui 默认字体
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.clone());
    }
    ctx.set_fonts(fonts);
}

/// 窗口图标（取自 `native/assets/icon.png`，与安装包图标同一份素材）。
pub fn load_icon() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!("../../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(egui::IconData {
        rgba: img.as_raw().clone(),
        width: img.width(),
        height: img.height(),
    })
}
