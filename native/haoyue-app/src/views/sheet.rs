//! 排版工具：模板 → 导入照片 → 分页预览导出 → 打印。
//!
//! 排版几何全部来自 [`haoyue_core::layout`]（与网页版同一套标定参数），
//! 本模块只负责读图、拼版渲染与导出/打印交互。

use std::path::PathBuf;

use haoyue_core::encode::{self, Format};
use haoyue_core::layout::{self, Opts};
use haoyue_core::specs;
use image::{imageops, Rgba, RgbaImage};

use crate::app::{Toast, ToastKind};
use crate::theme::{fs, Palette};

pub const STEPS: &[&str] = &["选择模板", "导入照片", "预览导出", "打印"];

/// 一张待排版照片。
struct Item {
    path: PathBuf,
    name: String,
    count: u32,
    loaded: Option<RgbaImage>,
}

impl Item {
    fn image(&mut self) -> Option<&RgbaImage> {
        if self.loaded.is_none() {
            self.loaded = encode::load(&self.path).ok();
        }
        self.loaded.as_ref()
    }
}

pub struct SheetView {
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    step: usize,
    spec_id: String,
    paper: String,
    /// 相纸横放
    landscape: bool,
    /// 四边安全边距（毫米）
    margin_mm: f32,
    cutlines: bool,
    default_count: u32,
    items: Vec<Item>,
    page: usize,
    preview: Option<RgbaImage>,
    tex: Option<egui::TextureHandle>,
    dirty: bool,
    quality: u8,
    copies: u32,
    printer: String,
    /// 打印机列表缓存（进入打印页加载一次，「刷新打印机列表」重新枚举）
    printers: Vec<String>,
    printers_loaded: bool,
}

impl Default for SheetView {
    fn default() -> Self {
        Self {
            step: 0,
            pane_width: 300.0,
            spec_id: "1inch".to_owned(),
            paper: "6inch".to_owned(),
            landscape: false,
            margin_mm: 5.0,
            cutlines: true,
            default_count: 1,
            items: Vec::new(),
            page: 0,
            preview: None,
            tex: None,
            dirty: true,
            quality: 92,
            copies: 1,
            printer: String::new(),
            printers: Vec::new(),
            printers_loaded: false,
        }
    }
}

impl SheetView {
    /// 当前排版参数（纸张方向 + 边距毫米换算 300DPI 像素）。
    fn opts(&self) -> Opts {
        let px = (self.margin_mm.max(0.0) / 25.4 * 300.0).round() as u32;
        Opts {
            margin_x: Some(px),
            margin_y: Some(px),
            landscape: self.landscape,
            ..Default::default()
        }
    }

    fn paper_name(&self) -> &'static str {
        layout::paper_oriented(&self.paper, self.landscape).name
    }

    /// 追加外部来源图片（「照片」模块成品），不需要磁盘路径。
    pub fn add_external_image(&mut self, name: String, img: RgbaImage) {
        let clean = if name.trim().is_empty() {
            "照片成品".to_owned()
        } else {
            name.trim().to_owned()
        };
        self.items.push(Item {
            path: PathBuf::new(),
            name: clean,
            count: self.default_count,
            loaded: Some(img),
        });
        self.dirty = true;
        self.tex = None;
        self.page = 0;
    }

    /// 追加窗口拖入的图片，返回接受的数量。
    pub fn handle_dropped(&mut self, paths: &[PathBuf]) -> usize {
        let mut n = 0usize;
        for path in paths {
            let ok = path
                .extension()
                .map(|e| {
                    matches!(
                        e.to_string_lossy().to_ascii_lowercase().as_str(),
                        "jpg" | "jpeg" | "png" | "webp" | "bmp"
                    )
                })
                .unwrap_or(false);
            if !ok {
                continue;
            }
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            self.items.push(Item {
                path: path.clone(),
                name,
                count: self.default_count,
                loaded: None,
            });
            n += 1;
        }
        if n > 0 {
            self.dirty = true;
            self.tex = None;
            self.page = 0;
        }
        n
    }

    /// 返回 true 表示用户点击了「使用照片成品」，由上层向照片模块取成品。
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) -> bool {
        let mut want_photo = false;
        super::panel(ui, p, |ui| {
            super::page_header(ui, p, "排版工具", "模板排版 · 逐张份数 · 分页导出与打印");
            // 没有导入照片时，只允许在「模板 / 导入」之间来回
            let max_step = if self.items.is_empty() { 1 } else { 3 };
            if let Some(step) = super::step_bar(ui, p, STEPS, self.step, max_step) {
                self.step = step;
                if step == 2 {
                    self.ensure_preview(ctx, toast);
                }
            }
            super::divider(ui, p);
            match self.step {
                0 => self.ui_template(ui, p),
                1 => want_photo = self.ui_import(ui, p, toast, ctx),
                2 => self.ui_preview(ui, p, toast, ctx),
                _ => self.ui_print(ui, p, toast, ctx),
            }
        });
        want_photo
    }

    fn ui_template(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "排版设置");
                super::form_row(ui, p, "证件规格", |ui| {
                    egui::ComboBox::from_id_salt("sheet-spec")
                        .width(150.0)
                        .selected_text(specs::by_id(&self.spec_id).name)
                        .show_ui(ui, |ui| {
                            for spec in specs::SPECS {
                                if ui
                                    .selectable_value(
                                        &mut self.spec_id,
                                        spec.id.to_owned(),
                                        spec.name,
                                    )
                                    .changed()
                                {
                                    self.dirty = true;
                                }
                            }
                        });
                });
                let spec = specs::by_id(&self.spec_id);
                super::hint(
                    ui,
                    p,
                    &format!(
                        "{} · {}×{}px · {}DPI",
                        spec.desc, spec.px_w, spec.px_h, spec.dpi
                    ),
                );
                super::form_row(ui, p, "每张份数", |ui| {
                    if ui
                        .add(egui::DragValue::new(&mut self.default_count).range(1..=99))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    super::hint(ui, p, "导入后可逐张调整");
                });
                super::form_row(ui, p, "相纸", |ui| {
                    egui::ComboBox::from_id_salt("sheet-paper")
                        .width(150.0)
                        .selected_text(layout::paper(&self.paper).name)
                        .show_ui(ui, |ui| {
                            for paper in layout::PAPERS {
                                if ui
                                    .selectable_value(
                                        &mut self.paper,
                                        paper.key.to_owned(),
                                        paper.name,
                                    )
                                    .changed()
                                {
                                    self.dirty = true;
                                }
                            }
                        });
                });
                super::form_row(ui, p, "纸张方向", |ui| {
                    if ui
                        .selectable_value(&mut self.landscape, false, "竖向")
                        .changed()
                    {
                        self.dirty = true;
                    }
                    if ui
                        .selectable_value(&mut self.landscape, true, "横向")
                        .changed()
                    {
                        self.dirty = true;
                    }
                });
                super::form_row(ui, p, "安全边距", |ui| {
                    if ui
                        .add(
                            egui::Slider::new(&mut self.margin_mm, 0.0..=15.0)
                                .suffix(" mm")
                                .fixed_decimals(1),
                        )
                        .changed()
                    {
                        self.dirty = true;
                    }
                });
                if ui.checkbox(&mut self.cutlines, "打印裁切线").changed() {
                    self.dirty = true;
                }
                ui.add_space(4.0);
                if super::primary_button(ui, p, "下一步：导入照片").clicked() {
                    self.step = 1;
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| self.template_stage(ui, p));
        });
    }

    /// 右侧：整版容量示意（按相纸比例画出网格）。
    fn template_stage(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let spec = specs::by_id(&self.spec_id);
        let paper = layout::paper_oriented(&self.paper, self.landscape);
        let cap = layout::sheet_capacity(spec.px_w, spec.px_h, &self.paper, &self.opts());
        ui.horizontal(|ui| {
            super::section_title(ui, p, "整版预览");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                super::chip(ui, p, &format!("{} 张 / 版", cap.capacity), p.accent);
            });
        });
        super::hint(
            ui,
            p,
            &format!(
                "{} · {}×{}px · 300DPI · {} 列 × {} 行",
                paper.name, paper.w, paper.h, cap.cols, cap.rows
            ),
        );
        ui.add_space(8.0);

        let avail = ui.available_size();
        let max_w = (avail.x - 4.0).max(120.0);
        let max_h = (avail.y - 70.0).max(140.0);
        let k = (max_w / paper.w as f32).min(max_h / paper.h as f32);
        let size = egui::vec2(paper.w as f32 * k, paper.h as f32 * k);
        let (rect, _) = ui
            .vertical_centered(|ui| ui.allocate_exact_size(size, egui::Sense::hover()))
            .inner;
        let painter = ui.painter();
        painter.rect_filled(rect, egui::CornerRadius::same(4), egui::Color32::WHITE);
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );
        if cap.capacity > 0 {
            let gap = layout::GAP as f32 * k;
            let margin = (self.margin_mm.max(0.0) / 25.4 * 300.0) * k;
            let inner = rect.shrink(margin.max(4.0));
            let slot_w = (inner.width() - gap * (cap.cols.saturating_sub(1)) as f32)
                / cap.cols.max(1) as f32;
            let slot_h = (inner.height() - gap * (cap.rows.saturating_sub(1)) as f32)
                / cap.rows.max(1) as f32;
            // 保持证件照比例，短边贴合槽位
            let aspect = spec.px_w as f32 / spec.px_h as f32;
            let mut cw = slot_w;
            let mut ch = cw / aspect;
            if ch > slot_h {
                ch = slot_h;
                cw = ch * aspect;
            }
            for row in 0..cap.rows {
                for col in 0..cap.cols {
                    let x = inner.left() + col as f32 * (slot_w + gap) + (slot_w - cw) * 0.5;
                    let y = inner.top() + row as f32 * (slot_h + gap) + (slot_h - ch) * 0.5;
                    let cell = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cw, ch));
                    painter.rect_filled(cell, egui::CornerRadius::same(2), p.accent_soft);
                    painter.rect_stroke(
                        cell,
                        egui::CornerRadius::same(2),
                        egui::Stroke::new(1.0_f32, p.accent.gamma_multiply(0.8)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        ui.add_space(10.0);
        // 窄窗口下两段说明若同行两端对齐会叠在一起，改为上下两行
        super::hint(
            ui,
            p,
            &format!(
                "整版可排 {} 张 · 裁切线{}",
                cap.capacity,
                if self.cutlines {
                    "已开启"
                } else {
                    "已关闭"
                }
            ),
        );
        super::hint(ui, p, "导出按 300DPI 注入物理分辨率，可直接送印");
    }

    fn ui_import(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) -> bool {
        let mut remove: Option<usize> = None;
        let mut want_photo = false;
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "导入照片");
                if super::primary_button(ui, p, "选择照片文件…").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                        .pick_files()
                    {
                        for path in files {
                            let name = path
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            self.items.push(Item {
                                path,
                                name,
                                count: self.default_count,
                                loaded: None,
                            });
                        }
                        self.dirty = true;
                        self.tex = None;
                        self.page = 0;
                    }
                }
                if super::icon_button(ui, p, "使用照片成品").clicked() {
                    want_photo = true;
                }
                if super::icon_button(ui, p, "清空已导入").clicked() {
                    self.items.clear();
                    self.preview = None;
                    self.tex = None;
                    self.dirty = true;
                }
                super::hint(ui, p, &format!("已导入 {} 张", self.items.len()));
                super::divider(ui, p);
                super::form_row(ui, p, "合计张数", |ui| {
                    ui.label(
                        egui::RichText::new(format!("{} 张", self.total_count()))
                            .size(fs::BODY)
                            .strong()
                            .color(p.text),
                    );
                });
                super::form_row(ui, p, "预计页数", |ui| {
                    ui.label(
                        egui::RichText::new(format!("{} 页", self.page_count()))
                            .size(fs::BODY)
                            .color(p.text),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "上一步").clicked() {
                        self.step = 0;
                    }
                    if super::primary_button_enabled(
                        ui,
                        p,
                        !self.items.is_empty(),
                        "下一步：预览打印",
                    )
                    .clicked()
                    {
                        self.step = 2;
                        self.ensure_preview(ctx, toast);
                    }
                });
                if self.items.is_empty() {
                    super::hint(ui, p, "提示：导入后可逐张设置份数");
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "已导入照片");
                if self.items.is_empty() {
                    super::empty_state(ui, p, "还没有照片", "先在左侧选择要排版的照片");
                    return;
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        super::table(
                            ui,
                            p,
                            &["序号", "文件名", "份数", "操作"],
                            self.items.len(),
                            |ui, idx| {
                                super::cell_dim(ui, p, format!("{:02}", idx + 1));
                                super::cell(ui, p, super::elide(&self.items[idx].name, 32));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut self.items[idx].count)
                                            .range(1..=99),
                                    )
                                    .changed()
                                {
                                    self.dirty = true;
                                    self.tex = None;
                                }
                                if super::icon_button(ui, p, "移除").clicked() {
                                    remove = Some(idx);
                                }
                            },
                        );
                    });
            });
        });
        if let Some(idx) = remove {
            self.items.remove(idx);
            self.dirty = true;
            self.tex = None;
        }
        want_photo
    }

    fn total_count(&self) -> u32 {
        self.items.iter().map(|i| i.count).sum()
    }

    fn page_count(&self) -> u32 {
        let spec = specs::by_id(&self.spec_id);
        let cap = layout::sheet_capacity(spec.px_w, spec.px_h, &self.paper, &self.opts());
        let total = self.total_count();
        if cap.capacity == 0 || total == 0 {
            return 0;
        }
        total.div_ceil(cap.capacity)
    }

    /// 渲染第 `page` 页（`scale` 为相对 300DPI 像素的缩放）。
    fn render_page(&mut self, page: u32, scale: f32) -> Option<RgbaImage> {
        let spec = specs::by_id(&self.spec_id);
        let total = self.total_count();
        if total == 0 {
            return None;
        }
        let plan = layout::layout_batch(spec.px_w, spec.px_h, total, &self.paper, &self.opts())?;
        let pageplan = plan.pages.get(page as usize)?;

        // 展开「照片 → 格序号」映射
        let mut order: Vec<usize> = Vec::with_capacity(total as usize);
        for (idx, item) in self.items.iter().enumerate() {
            for _ in 0..item.count {
                order.push(idx);
            }
        }

        let w = ((plan.width as f32 * scale).round() as u32).max(1);
        let h = ((plan.height as f32 * scale).round() as u32).max(1);
        let mut out = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
        let cell_w = ((spec.px_w as f32 * scale).round() as u32).max(1);
        let cell_h = ((spec.px_h as f32 * scale).round() as u32).max(1);
        for pl in &pageplan.placements {
            let Some(&photo_idx) = order.get(pl.cell) else {
                continue;
            };
            let Some(img) = self.items.get_mut(photo_idx).and_then(|i| i.image()) else {
                continue;
            };
            let cell = image::imageops::resize(img, cell_w, cell_h, imageops::FilterType::Lanczos3);
            let x = (pl.x as f32 * scale).round() as i64;
            let y = (pl.y as f32 * scale).round() as i64;
            imageops::overlay(&mut out, &cell, x, y);
        }
        if self.cutlines {
            let stroke = Rgba([180, 180, 180, 255]);
            for pl in &pageplan.placements {
                let x0 = (pl.x as f32 * scale).round() as i32;
                let y0 = (pl.y as f32 * scale).round() as i32;
                let x1 = ((pl.x + pl.w as i32) as f32 * scale).round() as i32;
                let y1 = ((pl.y + pl.h as i32) as f32 * scale).round() as i32;
                for x in x0..x1 {
                    if x >= 0 && x < w as i32 {
                        put(&mut out, x, y0, stroke);
                        put(&mut out, x, y1.min(h as i32 - 1), stroke);
                    }
                }
                for y in y0..y1 {
                    if y >= 0 && y < h as i32 {
                        put(&mut out, x0, y, stroke);
                        put(&mut out, x1.min(w as i32 - 1), y, stroke);
                    }
                }
            }
        }
        Some(out)
    }

    fn ensure_preview(&mut self, ctx: &egui::Context, toast: &mut Toast) {
        if !self.dirty && self.tex.is_some() {
            return;
        }
        self.dirty = false;
        if self.page_count() == 0 {
            self.preview = None;
            self.tex = None;
            toast.show(ctx, ToastKind::Info, "请先导入照片");
            return;
        }
        self.page = self.page.min(self.page_count().saturating_sub(1) as usize);
        match self.render_page(self.page as u32, 0.25) {
            Some(img) => {
                self.preview = Some(img.clone());
                super::photo::set_texture_public(ctx, &mut self.tex, "sheet-preview", &img);
            }
            None => {
                self.preview = None;
                self.tex = None;
            }
        }
    }

    fn ui_preview(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        self.ensure_preview(ctx, toast);
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "导出设置");
                if ui.checkbox(&mut self.cutlines, "打印裁切线").changed() {
                    self.dirty = true;
                    self.ensure_preview(ctx, toast);
                }
                super::slider_row(ui, p, "JPEG 质量", |ui| {
                    ui.add(egui::Slider::new(&mut self.quality, 50..=100));
                });
                super::divider(ui, p);
                if super::primary_button(ui, p, "保存当前页").clicked() {
                    self.save_page(None, toast, ctx);
                }
                if super::icon_button(ui, p, "保存全部分页").clicked() {
                    self.save_all(toast, ctx);
                }
                if super::icon_button(ui, p, "打印…").clicked() {
                    self.step = 3;
                }
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "上一步").clicked() {
                        self.step = 1;
                    }
                    if super::icon_button(ui, p, "选择模板").clicked() {
                        self.step = 0;
                    }
                });
                super::hint(ui, p, "导出的排版图按 300DPI 注入物理分辨率，可直接送印");
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                let total_pages = self.page_count();
                let spec = specs::by_id(&self.spec_id);
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "分页预览");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if total_pages > 1 {
                            if super::icon_button(ui, p, "下一页").clicked()
                                && self.page + 1 < total_pages as usize
                            {
                                self.page += 1;
                                self.dirty = true;
                                self.ensure_preview(ctx, toast);
                            }
                            ui.label(
                                egui::RichText::new(format!("{} / {}", self.page + 1, total_pages))
                                    .size(fs::SMALL)
                                    .color(p.text_dim),
                            );
                            if super::icon_button(ui, p, "上一页").clicked() && self.page > 0 {
                                self.page -= 1;
                                self.dirty = true;
                                self.ensure_preview(ctx, toast);
                            }
                        }
                    });
                });
                super::hint(
                    ui,
                    p,
                    &format!(
                        "{} · {} · 共 {} 页 · 合计 {} 张",
                        spec.name,
                        self.paper_name(),
                        total_pages,
                        self.total_count()
                    ),
                );
                ui.add_space(8.0);
                match self.tex.clone() {
                    Some(tex) => {
                        super::figure(ui, p, &tex);
                    }
                    None => {
                        super::empty_state(ui, p, "暂无排版内容", "返回上一步导入照片后会自动排版");
                    }
                }
            });
        });
    }

    fn save_page(&mut self, path: Option<PathBuf>, toast: &mut Toast, ctx: &egui::Context) {
        let Some(img) = self.render_page(self.page as u32, 1.0) else {
            toast.show(ctx, ToastKind::Err, "排版渲染失败");
            return;
        };
        let path = match path {
            Some(p) => p,
            None => {
                let name = format!(
                    "{}_{}排版_第{}页.jpg",
                    specs::by_id(&self.spec_id).name,
                    self.paper_name(),
                    self.page + 1
                );
                match rfd::FileDialog::new().set_file_name(name).save_file() {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        match encode::save(
            &path,
            &img,
            Format::Jpeg,
            self.quality,
            300,
            [255, 255, 255],
        ) {
            Ok(()) => toast.show(ctx, ToastKind::Ok, format!("已保存：{}", path.display())),
            Err(e) => toast.show(ctx, ToastKind::Err, e),
        }
    }

    fn save_all(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let pages = self.page_count();
        for page in 0..pages {
            let Some(img) = self.render_page(page, 1.0) else {
                continue;
            };
            let name = format!(
                "{}_{}排版_第{}页.jpg",
                specs::by_id(&self.spec_id).name,
                self.paper_name(),
                page + 1
            );
            if let Err(e) = encode::save(
                &dir.join(name),
                &img,
                Format::Jpeg,
                self.quality,
                300,
                [255, 255, 255],
            ) {
                toast.show(ctx, ToastKind::Err, e);
                return;
            }
        }
        toast.show(
            ctx,
            ToastKind::Ok,
            format!("已保存 {pages} 页到 {}", dir.display()),
        );
    }

    fn ui_print(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        if !self.printers_loaded {
            self.printers_loaded = true;
            self.printers = crate::printing::printers();
            if self.printer.is_empty() {
                self.printer = crate::printing::default_printer();
            }
        }
        let printers = self.printers.clone();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "打印设置");
                super::form_row(ui, p, "打印机", |ui| {
                    egui::ComboBox::from_id_salt("sheet-printer")
                        .width(150.0)
                        .selected_text(if self.printer.is_empty() {
                            printers
                                .first()
                                .cloned()
                                .unwrap_or_else(|| "未检测到打印机".to_owned())
                        } else {
                            self.printer.clone()
                        })
                        .show_ui(ui, |ui| {
                            for name in &printers {
                                ui.selectable_value(&mut self.printer, name.clone(), name);
                            }
                        });
                });
                super::form_row(ui, p, "份数", |ui| {
                    ui.add(egui::DragValue::new(&mut self.copies).range(1..=99));
                });
                if super::icon_button(ui, p, "刷新打印机列表").clicked() {
                    self.printers = crate::printing::printers();
                    self.printer = crate::printing::default_printer();
                }
                super::divider(ui, p);
                let can = !printers.is_empty();
                if super::primary_button_enabled(ui, p, can, "开始打印").clicked() {
                    let Some(img) = self.render_page(self.page as u32, 1.0) else {
                        toast.show(ctx, ToastKind::Err, "没有可打印的内容");
                        return;
                    };
                    let printer = if self.printer.is_empty() {
                        printers.first().cloned().unwrap_or_default()
                    } else {
                        self.printer.clone()
                    };
                    match crate::printing::print_image(&img, &printer, self.copies) {
                        Ok(()) => toast.show(ctx, ToastKind::Ok, "已发送到打印机"),
                        Err(e) => toast.show(ctx, ToastKind::Err, e),
                    }
                }
                if super::icon_button(ui, p, "上一步").clicked() {
                    self.step = 2;
                }
                if printers.is_empty() {
                    ui.label(
                        egui::RichText::new("系统未安装打印机")
                            .size(fs::SMALL)
                            .color(p.warn),
                    );
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                let spec = specs::by_id(&self.spec_id);
                super::section_title(ui, p, "打印预览");
                super::hint(
                    ui,
                    p,
                    &format!(
                        "{} · {} · 第 {} / {} 页 · 每页 {} 张 · 共打印 {} 份",
                        spec.name,
                        self.paper_name(),
                        self.page + 1,
                        self.page_count().max(1),
                        layout::sheet_capacity(spec.px_w, spec.px_h, &self.paper, &self.opts())
                            .capacity,
                        self.copies
                    ),
                );
                ui.add_space(8.0);
                match self.tex.clone() {
                    Some(tex) => {
                        super::figure(ui, p, &tex);
                    }
                    None => {
                        super::empty_state(ui, p, "暂无打印内容", "返回上一步导入照片并生成排版")
                    }
                }
                ui.add_space(6.0);
                super::hint(ui, p, "按相纸实际尺寸打印（六寸 102×152mm），不做任何缩放");
            });
        });
    }
}

fn put(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    img.put_pixel(x as u32, y as u32, color);
}
