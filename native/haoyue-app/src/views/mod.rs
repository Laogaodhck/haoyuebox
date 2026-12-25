//! 各模块视图。每个模块一个文件，内部再分子功能页签。

pub mod archive;
pub mod batch;
pub mod docs;
pub mod home;
pub mod icons;
pub mod photo;
pub mod sheet;
pub mod system;

use crate::theme::{fs, radius, Palette};
use icons::Icon;

/// 模块页头：大标题 + 一句话说明。
pub fn page_header(ui: &mut egui::Ui, p: &Palette, title: &str, desc: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(fs::TITLE)
            .strong()
            .color(p.text),
    );
    if !desc.is_empty() {
        ui.add_space(1.0);
        ui.label(egui::RichText::new(desc).size(fs::SMALL).color(p.text_dim));
    }
    ui.add_space(6.0);
}

/// 小节标题。
pub fn section_title(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(fs::SECTION)
            .strong()
            .color(p.text),
    );
    ui.add_space(2.0);
}

/// 两个颜色线性混合。
fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// 通用自绘按钮：图标 + 文案，统一圆角/边距/禁用态配色。
///
/// 不用 `ui.add_enabled` 的原因：egui 会对禁用控件整体乘一层 `disabled_alpha`，
/// 浅色主题下禁用主按钮的文字与底色被冲淡到几乎不可读；这里直接按配色表绘制。
fn paint_button(
    ui: &mut egui::Ui,
    p: &Palette,
    enabled: bool,
    primary: bool,
    icon: Option<Icon>,
    label: &str,
) -> egui::Response {
    let fg = if !enabled {
        p.text_dim
    } else if primary {
        p.on_accent()
    } else {
        p.text
    };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), egui::FontId::proportional(fs::BODY), fg);
    let icon_size = 15.0_f32;
    let gap = 6.0_f32;
    let pad_x = 13.0_f32;
    let pad_y = 6.0_f32;
    let icon_w = if icon.is_some() { icon_size + gap } else { 0.0 };
    let text_size = galley.size();
    let size = egui::vec2(
        pad_x * 2.0 + icon_w + text_size.x,
        (pad_y * 2.0 + text_size.y).max(30.0),
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let (fill, stroke, fg_draw) = if primary {
        if !enabled {
            (p.canvas, egui::Stroke::new(1.0_f32, p.border), p.text_dim)
        } else if pressed {
            (
                mix(p.accent, egui::Color32::BLACK, 0.14),
                egui::Stroke::new(1.0_f32, p.accent),
                p.on_accent(),
            )
        } else if hovered {
            (
                mix(p.accent, egui::Color32::WHITE, 0.14),
                egui::Stroke::new(1.0_f32, p.accent),
                p.on_accent(),
            )
        } else {
            (p.accent, egui::Stroke::NONE, p.on_accent())
        }
    } else if !enabled {
        (
            p.hover,
            egui::Stroke::new(1.0_f32, p.border.gamma_multiply(0.7)),
            p.text_dim.gamma_multiply(0.75),
        )
    } else if pressed {
        (p.accent_soft, egui::Stroke::new(1.0_f32, p.accent), p.text)
    } else if hovered {
        (
            p.border,
            egui::Stroke::new(1.0_f32, p.accent.gamma_multiply(0.75)),
            p.text,
        )
    } else {
        (p.hover, egui::Stroke::new(1.0_f32, p.border), p.text)
    };

    let painter = ui.painter().clone();
    painter.rect(
        rect,
        egui::CornerRadius::same(radius::MD),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let cy = rect.center().y;
    let mut x = rect.left() + pad_x;
    if let Some(ic) = icon {
        let irect = egui::Rect::from_center_size(
            egui::pos2(x + icon_size * 0.5, cy),
            egui::vec2(icon_size, icon_size),
        );
        icons::paint(&painter, irect, ic, fg_draw, 1.4);
        x += icon_size + gap;
    }
    let text_pos = egui::pos2(x, cy - text_size.y * 0.5);
    painter.galley(text_pos, galley, fg_draw);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// 带图标的文本按钮：图标按文案关键字自动匹配，用于替换裸 `ui.button(...)`。
pub fn icon_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    paint_button(ui, p, true, false, icons::for_label(label), label)
}

/// 指定图标的文本按钮。
pub fn icon_button_with(ui: &mut egui::Ui, p: &Palette, icon: Icon, label: &str) -> egui::Response {
    paint_button(ui, p, true, false, Some(icon), label)
}

/// 带图标 + 启用态的文本按钮（对应 `ui.add_enabled(cond, ui.button(...))`）。
pub fn icon_button_enabled(
    ui: &mut egui::Ui,
    p: &Palette,
    enabled: bool,
    label: &str,
) -> egui::Response {
    paint_button(ui, p, enabled, false, icons::for_label(label), label)
}

/// 辅助提示文字。
pub fn hint(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).size(fs::SMALL).color(p.text_dim));
}

/// 等宽辅助文字：路径、日志、参数等需要对齐的文本。
pub fn mono(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(fs::SMALL)
            .monospace()
            .color(p.text_dim),
    );
}

/// 分隔线：比 egui 默认分隔线更淡，上下留白统一。
pub fn divider(ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(5.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.line());
    ui.add_space(5.0);
}

/// 表单行：左侧固定宽度标签（右对齐文字基线），右侧放控件。
pub fn form_row<R>(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    const LABEL_W: f32 = 78.0;
    ui.horizontal(|ui| {
        let h = ui.spacing().interact_size.y;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(LABEL_W, h), egui::Sense::hover());
        ui.painter().text(
            egui::pos2(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(fs::BODY),
            p.text_dim,
        );
        add(ui)
    })
    .inner
}

/// 滑块表单行：左侧固定标签 + 滑轨 + 右侧数值，与其它表单行左对齐一致。
///
/// 原先直接 `ui.add(Slider::new(...).text("xx"))` 会把标签排在数值框右侧，
/// 与上下相邻的 `form_row` 视觉错位；统一走这个助手。
pub fn slider_row<R>(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    form_row(ui, p, label, |ui| {
        let avail = ui.available_width();
        ui.spacing_mut().slider_width = (avail - 74.0).clamp(70.0, 200.0);
        add(ui)
    })
}

/// 行内小图标（16px 线性图标 + 右侧间距），用于列表行前缀等场景。
pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, color: egui::Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::hover());
    let irect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    icons::paint(ui.painter(), irect, icon, color, 1.4);
    resp
}

/// 处理中提示行：转圈 + 说明文字。
pub fn busy_row(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(13.0).color(p.accent));
        ui.label(egui::RichText::new(text).size(fs::SMALL).color(p.text_dim));
    });
}

/// 后台任务状态行：已知总量时显示进度条，否则转圈；右侧附「取消」按钮。
///
/// 取消通过 `Job` 内部的原子令牌通知工作线程（协作式，在条目边界生效）。
pub fn job_row<T: Send + 'static>(
    ui: &mut egui::Ui,
    p: &Palette,
    idle: &str,
    job: Option<&crate::task::Job<T>>,
) {
    let Some(job) = job else {
        return;
    };
    let (_done, total) = job.counts();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 72.0).max(120.0));
            if total > 0 {
                progress(ui, p, job.progress().unwrap_or(0.0), &job.status_text(idle));
            } else {
                busy_row(ui, p, &job.status_text(idle));
            }
        });
        let cancelling = job.is_cancelled();
        let label = if cancelling { "取消中…" } else { "取消" };
        if icon_button_enabled(ui, p, !cancelling, label).clicked() {
            job.cancel();
        }
    });
}

/// 内层分组卡片：用于在工作区内再包一层相关控件。
pub fn card<R>(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(egui::CornerRadius::same(radius::MD))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
        })
        .inner
}

/// 进度条：细轨道 + 强调色填充 + 右上角百分比。
pub fn progress(ui: &mut egui::Ui, p: &Palette, frac: f32, text: &str) {
    let frac = frac.clamp(0.0, 1.0);
    let w = ui.available_width().max(160.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 26.0), egui::Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.top()),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(fs::SMALL),
        p.text_dim,
    );
    let track = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.bottom() - 7.0),
        egui::vec2(w, 7.0),
    );
    ui.painter()
        .rect_filled(track, egui::CornerRadius::same(4), p.canvas);
    let fill_w = w * frac;
    if fill_w > 1.0 {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(track.min, egui::vec2(fill_w, track.height())),
            egui::CornerRadius::same(4),
            p.accent,
        );
    }
}

/// 步骤条：序号胶囊 + 名称，已完成打勾、当前步高亮；返回被点击的步骤（未切换时为 None）。
///
/// `max_step` 为可跳转的最大步骤（用于「未上传照片时不允许跳到后续步骤」之类的门禁）。
pub fn step_bar(
    ui: &mut egui::Ui,
    p: &Palette,
    steps: &[&str],
    current: usize,
    max_step: usize,
) -> Option<usize> {
    let mut picked = None;
    let dim_fg = p.text_dim.gamma_multiply(0.72);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, name) in steps.iter().enumerate() {
            if i > 0 {
                let (gap, _) = ui.allocate_exact_size(egui::vec2(8.0, 30.0), egui::Sense::hover());
                ui.painter().text(
                    gap.center(),
                    egui::Align2::CENTER_CENTER,
                    "›",
                    egui::FontId::proportional(fs::LABEL),
                    p.text_dim.gamma_multiply(0.7),
                );
            }
            let active = i == current;
            let done = i < current;
            let enabled = i <= max_step;
            let text_w = ui
                .painter()
                .layout_no_wrap(
                    (*name).to_owned(),
                    egui::FontId::proportional(fs::BODY),
                    p.text,
                )
                .size()
                .x;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(text_w + 44.0, 32.0), egui::Sense::click());
            let hovered = resp.hovered() && enabled && !active;
            let bg = if active {
                p.accent_soft
            } else if hovered {
                p.hover
            } else {
                egui::Color32::TRANSPARENT
            };
            let stroke = egui::Stroke::new(
                1.0_f32,
                if active {
                    p.accent
                } else if hovered {
                    p.border
                } else {
                    egui::Color32::TRANSPARENT
                },
            );
            ui.painter().rect(
                rect,
                egui::CornerRadius::same(radius::MD),
                bg,
                stroke,
                egui::StrokeKind::Inside,
            );
            let dot = egui::pos2(rect.left() + 17.0, rect.center().y);
            let (dot_bg, dot_fg, dot_text) = if active || done {
                (
                    p.accent,
                    p.on_accent(),
                    if done {
                        "✓".to_owned()
                    } else {
                        (i + 1).to_string()
                    },
                )
            } else {
                (
                    p.hover,
                    if enabled { p.text_dim } else { dim_fg },
                    (i + 1).to_string(),
                )
            };
            ui.painter().circle_filled(dot, 9.0, dot_bg);
            ui.painter().text(
                dot,
                egui::Align2::CENTER_CENTER,
                dot_text,
                egui::FontId::proportional(fs::SMALL),
                dot_fg,
            );
            ui.painter().text(
                egui::pos2(dot.x + 15.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                *name,
                egui::FontId::proportional(fs::BODY),
                if active {
                    p.text
                } else if enabled {
                    p.text_dim
                } else {
                    dim_fg
                },
            );
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() && enabled && !active {
                picked = Some(i);
            }
        }
    });
    picked
}

/// 表格：自动列宽 + 隔行底色；`row` 负责画第 idx 行的各单元格。
pub fn table(
    ui: &mut egui::Ui,
    p: &Palette,
    headers: &[&str],
    rows: usize,
    mut row: impl FnMut(&mut egui::Ui, usize),
) {
    let id = ui.next_auto_id();
    egui::Grid::new(id)
        .num_columns(headers.len())
        .spacing([16.0, 7.0])
        .striped(true)
        .show(ui, |ui| {
            for h in headers {
                ui.label(egui::RichText::new(*h).size(fs::SMALL).color(p.text_dim));
            }
            ui.end_row();
            for i in 0..rows {
                row(ui, i);
                ui.end_row();
            }
        });
}

/// 表格单元格（主文本）。
pub fn cell(ui: &mut egui::Ui, p: &Palette, text: impl Into<String>) {
    ui.label(
        egui::RichText::new(text.into())
            .size(fs::BODY)
            .color(p.text),
    );
}

/// 表格单元格（次要文本）。
pub fn cell_dim(ui: &mut egui::Ui, p: &Palette, text: impl Into<String>) {
    ui.label(
        egui::RichText::new(text.into())
            .size(fs::BODY)
            .color(p.text_dim),
    );
}

/// 列表缩略图缓存：按路径懒加载（限边 72px），超过上限整体清空重载。
const MAX_THUMBS: usize = 300;

pub struct Thumbs {
    edge: u32,
    map: std::collections::HashMap<std::path::PathBuf, Option<egui::TextureHandle>>,
    next_id: u64,
}

impl Default for Thumbs {
    fn default() -> Self {
        Self::new(72)
    }
}

impl Thumbs {
    /// 指定缩略图最长边像素（默认 72，卡片式列表可用更大尺寸）。
    pub fn new(edge: u32) -> Self {
        Self {
            edge: edge.max(16),
            map: Default::default(),
            next_id: 0,
        }
    }

    /// 列表前 `MAX_THUMBS` 行才加载缩略图，避免超大目录首帧批量解码卡顿。
    pub fn get_at(
        &mut self,
        ctx: &egui::Context,
        path: &std::path::Path,
        row: usize,
    ) -> Option<egui::TextureHandle> {
        if row >= MAX_THUMBS {
            return None;
        }
        self.get(ctx, path)
    }

    pub fn get(
        &mut self,
        ctx: &egui::Context,
        path: &std::path::Path,
    ) -> Option<egui::TextureHandle> {
        if let Some(v) = self.map.get(path) {
            return v.clone();
        }
        if self.map.len() > 600 {
            self.map.clear();
        }
        let handle = match haoyue_core::encode::load(path) {
            Ok(img) => {
                let small = haoyue_core::encode::limit_edge(&img, self.edge);
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [small.width() as usize, small.height() as usize],
                    small.as_raw(),
                );
                self.next_id += 1;
                Some(ctx.load_texture(
                    format!("thumb-{}", self.next_id),
                    ci,
                    egui::TextureOptions::LINEAR,
                ))
            }
            Err(_) => None,
        };
        self.map.insert(path.to_path_buf(), handle.clone());
        handle
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}

/// 表格缩略图单元格（40×28 自适应 contain，中心对齐）。
pub fn thumb_cell(ui: &mut egui::Ui, p: &Palette, tex: Option<egui::TextureHandle>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 28.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(3), p.canvas);
    match tex {
        Some(t) => {
            let sz = t.size_vec2();
            if sz.x > 0.0 && sz.y > 0.0 {
                let scale = (rect.width() / sz.x).min(rect.height() / sz.y);
                let draw = egui::vec2(sz.x * scale, sz.y * scale);
                let r = egui::Rect::from_center_size(rect.center(), draw);
                painter.image(
                    t.id(),
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        None => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "—",
                egui::FontId::proportional(fs::SMALL),
                p.text_dim,
            );
        }
    }
}

/// 长文本截断（按字符数），保证表格列宽稳定。
pub fn elide(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

/// 图片展示：按可用空间等比缩放，居中并加细边框。
pub fn figure(ui: &mut egui::Ui, p: &Palette, tex: &egui::TextureHandle) -> egui::Response {
    let size = tex.size_vec2();
    let avail = ui.available_size();
    let scale = (avail.x / size.x).min(avail.y / size.y).min(1.0);
    let draw = size * scale;
    let mut rect = egui::Rect::NOTHING;
    let resp = ui
        .vertical_centered(|ui| {
            let (r, resp) = ui.allocate_exact_size(draw, egui::Sense::hover());
            rect = r;
            resp
        })
        .inner;
    if rect.is_positive() {
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        ui.painter().rect_stroke(
            rect.expand(1.0),
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Outside,
        );
    }
    resp
}

/// 主按钮：强调色填充 + 白字。
pub fn primary_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    paint_button(ui, p, true, true, None, text)
}

/// 主按钮（带启用态）：禁用时用描边 + 弱化文字，避免「看起来能点」。
pub fn primary_button_enabled(
    ui: &mut egui::Ui,
    p: &Palette,
    enabled: bool,
    text: &str,
) -> egui::Response {
    paint_button(ui, p, enabled, true, None, text)
}

/// 工具条：一组按钮按统一间距横排，窄窗口自动换行。
pub fn toolbar(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui)
    });
}

/// 次要按钮：透明底 + 细描边（组件库，供各页面逐步替换旧写法）。
#[allow(dead_code)]
pub fn ghost_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(fs::BODY).color(p.text))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(radius::MD),
    )
}

/// 危险操作按钮：红字描边，悬停时红底（组件库，供各页面逐步替换旧写法）。
#[allow(dead_code)]
pub fn danger_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(fs::BODY).color(p.danger))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::new(1.0_f32, p.danger.gamma_multiply(0.6)))
            .corner_radius(radius::MD),
    )
}

/// 状态徽章：圆角小标签，用于「已加载 / 空闲 / 进行中」等状态（组件库，供各页面逐步替换旧写法）。
#[allow(dead_code)]
pub fn chip(ui: &mut egui::Ui, p: &Palette, text: &str, color: egui::Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(
            ui.painter()
                .layout_no_wrap(text.to_owned(), egui::FontId::proportional(fs::TINY), color)
                .size()
                .x
                + 16.0,
            19.0,
        ),
        egui::Sense::hover(),
    );
    let bg = if p.card.r() > 128 {
        color.gamma_multiply(0.14)
    } else {
        color.gamma_multiply(0.22)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(radius::SM), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(fs::TINY),
        color,
    );
    resp
}

/// 空状态：居中图标位 + 标题 + 说明。
pub fn empty_state(ui: &mut egui::Ui, p: &Palette, title: &str, desc: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        ui.label(egui::RichText::new("◌").size(30.0).color(p.border));
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(title)
                .size(fs::LABEL)
                .strong()
                .color(p.text_dim),
        );
        ui.add_space(2.0);
        ui.label(egui::RichText::new(desc).size(fs::SMALL).color(p.text_dim));
        ui.add_space(28.0);
    });
}

/// 模块内子功能页签（对应网页版每个模块下的子页菜单）。
///
/// 选中项下方画一条 2px 强调线，未选中项仅文字变暗，整体更像页签而非按钮。
pub fn subnav(ui: &mut egui::Ui, p: &Palette, items: &[&str], current: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (idx, name) in items.iter().enumerate() {
            let active = *current == idx;
            let text = egui::RichText::new(*name).size(fs::BODY).color(if active {
                p.text
            } else {
                p.text_dim
            });
            let btn = egui::Button::new(text)
                .fill(if active {
                    p.accent_soft
                } else {
                    egui::Color32::TRANSPARENT
                })
                .corner_radius(radius::SM);
            let resp = ui.add(btn);
            if active {
                let r = resp.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(r.left() + 8.0, r.bottom() - 2.0),
                        egui::vec2((r.width() - 16.0).max(0.0), 2.0),
                    ),
                    egui::CornerRadius::same(1),
                    p.accent,
                );
            }
            if resp.clicked() {
                *current = idx;
            }
        }
    });
}

/// 二级页面容器：铺满可用宽度的面板。
pub fn panel<R>(
    ui: &mut egui::Ui,
    p: &Palette,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let pad = if ui.available_width() < 760.0 || ui.available_height() < 620.0 {
        12
    } else {
        18
    };
    egui::Frame::new()
        .fill(p.panel)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(pad))
        .show(ui, |ui| {
            // Frame 会继承父级布局（横向分栏里就是横向），这里统一改回纵向
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                // 页面卡片撑满内容区，避免内容较少时下方露出大片底色
                ui.set_min_height(ui.available_height());
                add(ui)
            })
            .inner
        })
}

/// 最近一次参数栏实际绘制宽度（供拖拽手柄延续当前宽度，避免自适应收缩后拖动跳变）。
const PANE_RENDERED_ID: &str = "haoyue.pane_rendered_width";

/// 左参数栏容器：浅底卡片 + 自适应宽度，内容超出高度时可纵向滚动。
pub fn pane<R>(
    ui: &mut egui::Ui,
    p: &Palette,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let w = crate::responsive::effective_pane_width(width, ui.available_width());
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(PANE_RENDERED_ID), w));
    let view_h = (ui.available_height() - 28.0).max(120.0);
    egui::Frame::new()
        .fill(p.hover)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(w);
            // 参数栏内容比窗口高时（如 640 高窗口下的压缩页）可滚动到达底部按钮，
            // 避免主操作按钮被窗口下缘裁掉且无法触达。
            egui::ScrollArea::vertical()
                .id_salt("pane-scroll")
                .auto_shrink([false, false])
                .max_height(view_h)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height((view_h - 4.0).max(0.0));
                        add(ui)
                    })
                    .inner
                })
                .inner
        })
        .inner
}

/// 右侧工作区容器：浅底卡片 + 内边距 + 撑满高度，与左侧参数栏形成对等两栏。
pub fn work<R>(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let h = (ui.available_height() - 2.0).max(120.0);
    egui::Frame::new()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(egui::CornerRadius::same(radius::LG))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_min_height(h);
                ui.set_min_width(ui.available_width());
                add(ui)
            })
            .inner
        })
        .inner
}

/// 分栏拖拽把手：宽 8px，悬停/拖动时高亮并改光标；返回 (是否改变宽度, 是否刚结束拖动)。
pub fn pane_handle(ui: &mut egui::Ui, p: &Palette, width: &mut f32) -> (bool, bool) {
    let remaining = ui.available_width();
    // 当前这一帧实际绘制的参数栏宽度（已按窗口自适应钳制）
    let rendered = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(egui::Id::new(PANE_RENDERED_ID)))
        .unwrap_or(if *width <= 0.0 { 340.0 } else { *width });
    let row_total = rendered + remaining;
    // 分栏拖拽把手本身占 8px
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(8.0, ui.available_height()), egui::Sense::drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.painter().line_segment(
            [
                egui::pos2(rect.center().x, rect.top() + 12.0),
                egui::pos2(rect.center().x, rect.bottom() - 12.0),
            ],
            egui::Stroke::new(2.0_f32, p.accent),
        );
    }
    let mut changed = false;
    if resp.dragged() {
        let cur = rendered.clamp(216.0, 520.0);
        let (min_w, max_w) = crate::responsive::pane_drag_bounds(row_total);
        let next = (cur + resp.drag_delta().x).clamp(min_w, max_w);
        if (next - cur).abs() > 0.01 {
            *width = next;
            changed = true;
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(PANE_RENDERED_ID), next));
        }
    }
    (changed, resp.drag_stopped())
}

/// 模块卡片：徽章 + 标题 + 描述，整卡可点，悬停高亮。
pub fn module_card(
    ui: &mut egui::Ui,
    p: &Palette,
    badge: &str,
    title: &str,
    desc: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 94.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        egui::CornerRadius::same(12),
        if hovered { p.hover } else { p.card },
        egui::Stroke::new(1.0_f32, if hovered { p.accent } else { p.border }),
        egui::StrokeKind::Inside,
    );
    let badge_rect =
        egui::Rect::from_min_size(rect.min + egui::vec2(14.0, 14.0), egui::vec2(32.0, 32.0));
    painter.rect_filled(badge_rect, egui::CornerRadius::same(10), p.accent_soft);
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        badge,
        egui::FontId::proportional(fs::SECTION),
        p.accent,
    );
    painter.text(
        egui::pos2(badge_rect.right() + 12.0, badge_rect.top() + 4.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(fs::LABEL),
        p.text,
    );
    let galley = painter.layout(
        desc.to_owned(),
        egui::FontId::proportional(fs::SMALL),
        p.text_dim,
        (width - 76.0).max(60.0),
    );
    painter.galley(
        egui::pos2(badge_rect.right() + 12.0, badge_rect.top() + 24.0),
        galley,
        p.text_dim,
    );
    painter.text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "›",
        egui::FontId::proportional(16.0),
        if hovered {
            p.accent
        } else {
            p.text_dim.gamma_multiply(0.8)
        },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elide_按字符截断并加省略号() {
        assert_eq!(elide("你好世界", 4), "你好世界");
        assert_eq!(elide("你好世界", 2), "你好…");
        assert_eq!(elide("", 3), "");
        assert_eq!(elide("abc", 0), "…");
    }

    #[test]
    fn mix_线性插值与边界钳制() {
        let a = egui::Color32::from_rgb(0, 100, 200);
        let b = egui::Color32::from_rgb(100, 200, 0);
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        let m = mix(a, b, 0.5);
        assert_eq!((m.r(), m.g(), m.b()), (50, 150, 100));
        assert_eq!(mix(a, b, -1.0), a);
        assert_eq!(mix(a, b, 2.0), b);
    }
}
