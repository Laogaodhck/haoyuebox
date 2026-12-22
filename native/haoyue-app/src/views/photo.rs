//! 照片工具：证照生成（抠图换底 / 规格 / 导出）与图片转换、压缩、合成。

use std::path::PathBuf;
use std::sync::Arc;

use haoyue_core::compose::Mode;
use haoyue_core::crop::{self, Transform};
use haoyue_core::edit::{self, Mask, UndoStack};
use haoyue_core::encode::{self, Format};
use haoyue_core::layout::{self, Opts};
use haoyue_core::segment::{self, Matte, Segmenter};
use haoyue_core::skin;
use haoyue_core::specs::{self, Spec};
use image::{imageops, Rgba, RgbaImage};

use crate::app::{Toast, ToastKind};
use crate::assets;
use crate::task::{now_secs, Job};
use crate::theme::{fs, Palette};

pub const SUBNAV: &[&str] = &["证照生成", "图片转换", "图片压缩", "图片合成"];

const MODEL_FILE: &str = "hivision_modnet.onnx";
const PREVIEW_EDGE: u32 = 900;

/// 证照流程步骤。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Step {
    #[default]
    Upload,
    Matte,
    Spec,
    Export,
}

impl Step {
    fn index(self) -> usize {
        match self {
            Step::Upload => 0,
            Step::Matte => 1,
            Step::Spec => 2,
            Step::Export => 3,
        }
    }
}

/// 后台任务产出。
enum JobOutcome {
    /// 抠图完成：会话 + 蒙版。
    Matte(Box<Result<(Arc<Segmenter>, Matte), String>>),
    /// 批量转码完成：每行一条结果。
    Batch(Result<Vec<BatchRow>, String>),
}

struct BatchRow {
    name: String,
    before: u64,
    after: u64,
}

/// 待处理图片条目。
struct PickItem {
    path: PathBuf,
    w: u32,
    h: u32,
    bytes: u64,
}

/// 图片格式（转换面板）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConvFmt {
    Jpeg,
    Png,
    Webp,
}

impl ConvFmt {
    fn ext(self) -> &'static str {
        match self {
            ConvFmt::Jpeg => "jpg",
            ConvFmt::Png => "png",
            ConvFmt::Webp => "webp",
        }
    }
}

/// 压缩输出格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmpFmt {
    Keep,
    Jpeg,
    Png,
}

pub struct PhotoView {
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    pub tab: usize,
    // ---------- 证照生成 ----------
    step: Step,
    source_name: String,
    /// 美白基准（整幅不透明照片，限边 1600）。
    base: Option<RgbaImage>,
    /// 工作图（= 基准图应用美白后的结果）。
    work: Option<RgbaImage>,
    base_preview: Option<RgbaImage>,
    preview: Option<RgbaImage>,
    skin_full: Vec<f32>,
    skin_preview: Vec<f32>,
    mask: Mask,
    mask_preview: Mask,
    undo: UndoStack,
    initial_mask: Option<Mask>,
    segmenter: Option<Arc<Segmenter>>,
    job: Option<Job<JobOutcome>>,
    error: Option<String>,
    tex: Option<egui::TextureHandle>,
    bg: [u8; 3],
    whiten: u8,
    tilt: f32,
    brush: f32,
    erase: bool,
    last_pt: Option<(f32, f32)>,
    spec_id: String,
    transform: Option<Transform>,
    /// 全分辨率合成图（规格裁剪的源图），按需重建。
    flat: Option<RgbaImage>,
    flat_dirty: bool,
    quality: u8,
    export_fmt: Format,
    sheet_paper: String,
    sheet_tex: Option<egui::TextureHandle>,
    crop_tex: Option<egui::TextureHandle>,
    show_cutlines: bool,
    printers: Vec<String>,
    printers_loaded: bool,
    printer: String,
    copies: u32,
    // ---------- 批量子功能 ----------
    convert_items: Vec<PickItem>,
    convert_fmt: ConvFmt,
    convert_quality: u8,
    convert_bg: [u8; 3],
    compress_items: Vec<PickItem>,
    compress_fmt: CmpFmt,
    compress_quality: u8,
    compress_edge: u32,
    compose_items: Vec<PickItem>,
    compose_mode: Mode,
    compose_cols: u32,
    compose_gap: u32,
    compose_bg: [u8; 3],
    compose_tex: Option<egui::TextureHandle>,
    compose_image: Option<RgbaImage>,
    batch_rows: Vec<BatchRow>,
    batch_note: String,
    /// 列表缩略图缓存（图片转换 / 图片压缩）。
    thumbs: super::Thumbs,
}

impl Default for PhotoView {
    fn default() -> Self {
        Self {
            tab: 0,
            pane_width: 290.0,
            step: Step::Upload,
            source_name: String::new(),
            base: None,
            work: None,
            base_preview: None,
            preview: None,
            skin_full: Vec::new(),
            skin_preview: Vec::new(),
            mask: Mask::new(1, 1),
            mask_preview: Mask::new(1, 1),
            undo: UndoStack::default(),
            initial_mask: None,
            segmenter: None,
            job: None,
            error: None,
            tex: None,
            bg: [255, 255, 255],
            whiten: 0,
            tilt: 0.0,
            brush: 30.0,
            erase: false,
            last_pt: None,
            spec_id: "1inch".to_owned(),
            transform: None,
            flat: None,
            flat_dirty: true,
            quality: 92,
            export_fmt: Format::Jpeg,
            sheet_paper: "6inch".to_owned(),
            sheet_tex: None,
            crop_tex: None,
            show_cutlines: true,
            printers: Vec::new(),
            printers_loaded: false,
            printer: String::new(),
            copies: 1,
            convert_items: Vec::new(),
            convert_fmt: ConvFmt::Jpeg,
            convert_quality: 92,
            convert_bg: [255, 255, 255],
            compress_items: Vec::new(),
            compress_fmt: CmpFmt::Keep,
            compress_quality: 80,
            compress_edge: 0,
            compose_items: Vec::new(),
            compose_mode: Mode::Horizontal,
            compose_cols: 3,
            compose_gap: 8,
            compose_bg: [255, 255, 255],
            compose_tex: None,
            compose_image: None,
            batch_rows: Vec::new(),
            batch_note: String::new(),
            thumbs: super::Thumbs::default(),
        }
    }
}

impl PhotoView {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
        settings: &mut crate::state::Settings,
    ) {
        // 记录进入本帧时的偏好快照，界面里改动后在帧尾落盘（规格 / 底色 / 导出格式 / 打印机）
        let snap = (
            self.bg,
            self.spec_id.clone(),
            fmt_key(self.export_fmt).to_owned(),
            self.printer.clone(),
        );
        super::panel(ui, p, |ui| {
            super::page_header(ui, p, "照片工具", "AI 抠图换底 · 证件规格 · 300DPI 导出");
            super::subnav(ui, p, SUBNAV, &mut self.tab);
            super::divider(ui, p);
            match self.tab {
                0 => self.ui_idphoto(ui, p, toast, ctx),
                1 => self.ui_convert(ui, p, toast, ctx),
                2 => self.ui_compress(ui, p, toast, ctx),
                _ => self.ui_compose(ui, p, toast, ctx),
            }
        });
        let cur = (
            self.bg,
            self.spec_id.clone(),
            fmt_key(self.export_fmt).to_owned(),
            self.printer.clone(),
        );
        if cur != snap {
            settings.photo_bg = hex_color(self.bg);
            settings.photo_spec = self.spec_id.clone();
            settings.export_format = fmt_key(self.export_fmt).to_owned();
            if !self.printer.is_empty() {
                settings.printer = self.printer.clone();
            }
            settings.save();
        }
    }

    /// 启动时把设置里的照片参数恢复进视图。
    pub fn apply_settings(&mut self, s: &crate::state::Settings) {
        if specs::SPECS.iter().any(|sp| sp.id == s.photo_spec) {
            self.spec_id = s.photo_spec.clone();
        }
        if let Some(rgb) = parse_hex(&s.photo_bg) {
            self.bg = rgb;
        }
        self.export_fmt = match s.export_format.as_str() {
            "png" => Format::Png,
            "webp" => Format::WebP,
            _ => Format::Jpeg,
        };
        if !s.printer.is_empty() {
            self.printer = s.printer.clone();
        }
    }

    /// 接收窗口级拖放：取第一张图片导入证照流程。
    pub fn handle_dropped(
        &mut self,
        paths: &[PathBuf],
        toast: &mut Toast,
        ctx: &egui::Context,
    ) -> bool {
        let pick = paths.iter().find(|p| {
            p.extension()
                .map(|e| {
                    matches!(
                        e.to_string_lossy().to_ascii_lowercase().as_str(),
                        "jpg" | "jpeg" | "png" | "webp" | "bmp"
                    )
                })
                .unwrap_or(false)
        });
        if let Some(path) = pick {
            self.load_photo(path.clone(), toast, ctx);
            true
        } else {
            false
        }
    }

    // ==================== 证照生成 ====================

    fn ui_idphoto(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        self.poll_job(toast, ctx);
        self.step_nav(ui, p, ctx);

        match self.step {
            Step::Upload => self.ui_upload(ui, p, toast, ctx),
            Step::Matte => self.ui_matte(ui, p, toast, ctx),
            Step::Spec => self.ui_spec(ui, p, toast, ctx),
            Step::Export => self.ui_export(ui, p, toast, ctx),
        }
    }

    fn step_nav(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        let names = ["上传照片", "抠图换底", "规格调整", "导出"];
        let max_step = if self.work.is_some() { 3 } else { 0 };
        let Some(i) = super::step_bar(ui, p, &names, self.step.index(), max_step) else {
            return;
        };
        self.step = match i {
            0 => Step::Upload,
            1 => Step::Matte,
            2 => Step::Spec,
            _ => Step::Export,
        };
        if self.step == Step::Spec {
            self.ensure_transform();
        }
        if self.step == Step::Export {
            self.prepare_export(ctx);
        }
    }

    fn ui_upload(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.add_space(10.0);
        // 上传区铺满剩余高度，大窗口下不留大片空白
        let drop_h = (ui.available_height() - 6.0).max(240.0);
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), drop_h),
            egui::Sense::click(),
        );
        let painter = ui.painter();
        let r = egui::CornerRadius::same(crate::theme::radius::LG);
        painter.rect_filled(rect, r, p.card);
        painter.rect_stroke(
            rect,
            r,
            egui::Stroke::new(1.5_f32, if resp.hovered() { p.accent } else { p.border }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center() - egui::vec2(0.0, 20.0),
            egui::Align2::CENTER_CENTER,
            "点击选择照片，或把照片拖进窗口",
            egui::FontId::proportional(crate::theme::fs::TITLE),
            p.text,
        );
        painter.text(
            rect.center() + egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            "支持 JPG / PNG / WebP；本地 AI 抠图，全程离线",
            egui::FontId::proportional(crate::theme::fs::SMALL),
            p.text_dim,
        );
        if resp.clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                .pick_file()
            {
                self.load_photo(path, toast, ctx);
            }
        }
        if let Some(err) = &self.error {
            ui.add_space(8.0);
            ui.colored_label(p.danger, err);
        }
        if self.job.is_some() {
            ui.add_space(10.0);
            super::busy_row(ui, p, "正在加载模型并智能识别人像…");
        }
    }

    fn load_photo(&mut self, path: PathBuf, toast: &mut Toast, ctx: &egui::Context) {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "证件照".to_owned())
            .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
        match encode::load(&path) {
            Ok(img) => {
                self.source_name = if name.is_empty() { "证件照".to_owned() } else { name };
                let work = segment::make_work_image(&img);
                let (w, h) = work.dimensions();
                let k = (PREVIEW_EDGE as f32 / w.max(h) as f32).min(1.0);
                let preview = if k < 1.0 {
                    imageops::resize(
                        &work,
                        ((w as f32 * k).round() as u32).max(1),
                        ((h as f32 * k).round() as u32).max(1),
                        imageops::FilterType::CatmullRom,
                    )
                } else {
                    work.clone()
                };
                self.base = Some(work.clone());
                self.work = Some(work);
                self.base_preview = Some(preview.clone());
                self.preview = Some(preview);
                self.error = None;
                self.whiten = 0;
                self.tilt = 0.0;
                self.undo.clear();
                self.flat_dirty = true;
                self.transform = None;
                self.tex = None;
                self.crop_tex = None;
                self.sheet_tex = None;
                self.start_segment(toast);
                let _ = ctx;
            }
            Err(e) => {
                toast.show(ctx, ToastKind::Err, e);
            }
        }
    }

    /// 启动抠图后台任务（模型只加载一次）。
    fn start_segment(&mut self, toast: &mut Toast) {
        let Some(work) = self.work.clone() else {
            return;
        };
        let existing = self.segmenter.clone();
        self.error = None;
        let now = now_secs();
        self.job = Some(Job::spawn("人像抠图", now, move || {
            let segmenter = match existing {
                Some(s) => Ok(s),
                None => {
                    let path = assets::model(MODEL_FILE);
                    match path {
                        Some(p) => Segmenter::load(&p).map(Arc::new),
                        None => Err(format!(
                            "未找到抠图模型 models/{MODEL_FILE}，请重新安装或把模型放到程序目录的 models/ 下"
                        )),
                    }
                }
            };
            let result = segmenter.and_then(|s| s.matte(&work).map(|m| (s, m)));
            JobOutcome::Matte(Box::new(result))
        }));
        let _ = toast;
    }

    fn poll_job(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        match job.poll() {
            None => {
                self.job = Some(job);
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
            Some(JobOutcome::Matte(result)) => match *result {
                Ok((segmenter, matte)) => {
                    self.segmenter = Some(segmenter);
                    let (w, h) = matte.alpha.dimensions();
                    self.mask = Mask::from_gray(&matte.alpha);
                    self.mask_preview = Mask::from_gray(&imageops::resize(
                        &matte.alpha,
                        self.preview.as_ref().map(|i| i.width()).unwrap_or(w),
                        self.preview.as_ref().map(|i| i.height()).unwrap_or(h),
                        imageops::FilterType::Triangle,
                    ));
                    self.initial_mask = Some(self.mask.clone());
                    self.undo.clear();
                    self.build_skin();
                    self.apply_whiten();
                    self.refresh_preview(ctx);
                    self.step = Step::Matte;
                    self.flat_dirty = true;
                    crate::diag::log(
                        "segment",
                        &format!("抠图完成，耗时 {}ms", matte.elapsed_ms),
                    );
                }
                Err(e) => {
                    // 抠图不可用时仍可手动涂抹：给出空蒙版并直接进入换底页
                    if let (Some(work), Some(preview)) = (&self.work, &self.base_preview) {
                        self.mask = Mask::new(work.width(), work.height());
                        self.mask_preview = Mask::new(preview.width(), preview.height());
                        self.initial_mask = Some(self.mask.clone());
                        self.undo.clear();
                        self.build_skin();
                        self.refresh_preview(ctx);
                        self.step = Step::Matte;
                    }
                    self.error = Some(e.clone());
                    crate::diag::log("segment", &e);
                    toast.show(ctx, ToastKind::Err, e);
                }
            },
            Some(JobOutcome::Batch(result)) => match result {
                Ok(rows) => {
                    self.batch_note = format!("完成 {} 张", rows.len());
                    self.batch_rows = rows;
                    toast.show(ctx, ToastKind::Ok, "处理完成");
                }
                Err(e) => {
                    self.batch_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
            },
        }
    }

    /// 计算肤色置信度（全分辨率与预览各一份）。
    fn build_skin(&mut self) {
        if let Some(work) = &self.work {
            self.skin_full = skin::skin_confidence(work, Some(&self.mask.data));
        }
        if let (Some(preview), Some(_)) = (&self.preview, &self.base_preview) {
            self.skin_preview = skin::skin_confidence(preview, Some(&self.mask_preview.data));
        }
    }

    /// 按当前美白强度从基准图重算工作图与预览图。
    fn apply_whiten(&mut self) {
        let strength = self.whiten as f32 / 100.0 * 0.5;
        if let Some(base) = &self.base {
            let mut img = base.clone();
            if strength > 0.0 {
                skin::whiten(&mut img, &self.skin_full, strength);
            }
            self.work = Some(img);
        }
        if let Some(base) = &self.base_preview {
            let mut img = base.clone();
            if strength > 0.0 {
                skin::whiten(&mut img, &self.skin_preview, strength);
            }
            self.preview = Some(img);
        }
        self.flat_dirty = true;
        self.crop_tex = None;
    }

    /// 重建预览合成图并上传为纹理。
    fn refresh_preview(&mut self, ctx: &egui::Context) {
        let (Some(preview), _) = (&self.preview, &self.mask_preview) else {
            return;
        };
        let out = edit::composite(preview, &self.mask_preview, self.bg, self.tilt);
        set_texture(ctx, &mut self.tex, "photo-preview", &out);
    }

    fn ui_matte(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                self.matte_tools(ui, p, toast, ctx)
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| self.matte_stage(ui, p, ctx));
        });
    }

    fn matte_tools(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        super::section_title(ui, p, "修补工具");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.erase, false, "补人像");
            ui.selectable_value(&mut self.erase, true, "擦背景");
        });
        super::slider_row(ui, p, "笔刷大小", |ui| {
            ui.add(egui::Slider::new(&mut self.brush, 4.0..=120.0).suffix(" px"));
        });
        ui.horizontal(|ui| {
            if super::icon_button(ui, p, "撤销").clicked() {
                if self.undo.undo(&mut self.mask) {
                    self.mask_preview = downscale_mask(&self.mask, &self.mask_preview);
                    self.refresh_preview(ctx);
                } else {
                    toast.show(ctx, ToastKind::Info, "没有可撤销的操作");
                }
            }
            if super::icon_button(ui, p, "重置蒙版").clicked() {
                if let Some(init) = &self.initial_mask {
                    self.mask = init.clone();
                    self.mask_preview = downscale_mask(&self.mask, &self.mask_preview);
                    self.undo.clear();
                    self.refresh_preview(ctx);
                    self.flat_dirty = true;
                }
            }
            if super::icon_button(ui, p, "重新抠图").clicked() {
                self.start_segment(toast);
            }
        });

        super::divider(ui, p);
        let mut whiten = self.whiten;
        super::slider_row(ui, p, "皮肤美白", |ui| {
            ui.add(egui::Slider::new(&mut whiten, 0..=100));
        });
        if whiten != self.whiten {
            self.whiten = whiten;
            self.apply_whiten();
            self.refresh_preview(ctx);
        }
        let mut tilt = self.tilt;
        super::slider_row(ui, p, "倾斜角度", |ui| {
            ui.add(egui::Slider::new(&mut tilt, -15.0..=15.0).suffix("°"));
        });
        if (tilt - self.tilt).abs() > f32::EPSILON {
            self.tilt = tilt;
            self.flat_dirty = true;
            self.refresh_preview(ctx);
        }
        if super::icon_button(ui, p, "回正").clicked() {
            self.tilt = 0.0;
            self.flat_dirty = true;
            self.refresh_preview(ctx);
        }

        super::divider(ui, p);
        super::section_title(ui, p, "换底色");
        ui.horizontal_wrapped(|ui| {
            for (name, color) in [
                ("白", [255u8, 255, 255]),
                ("蓝", [67, 142, 219]),
                ("亮蓝", [32, 128, 255]),
                ("红", [255, 60, 60]),
                ("深蓝", [30, 60, 160]),
                ("灰", [200, 200, 200]),
            ] {
                let selected = self.bg == color;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 6.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                ui.painter().rect_stroke(
                    rect,
                    6.0,
                    egui::Stroke::new(
                        if selected { 2.0_f32 } else { 1.0_f32 },
                        if selected { p.accent } else { p.border },
                    ),
                    egui::StrokeKind::Inside,
                );
                if resp.clicked() {
                    self.bg = color;
                    self.flat_dirty = true;
                    self.refresh_preview(ctx);
                }
                resp.on_hover_text(name);
            }
        });
        let mut custom = egui::Color32::from_rgb(self.bg[0], self.bg[1], self.bg[2]);
        if ui.color_edit_button_srgba(&mut custom).changed() {
            self.bg = [custom.r(), custom.g(), custom.b()];
            self.flat_dirty = true;
            self.refresh_preview(ctx);
        }

        super::divider(ui, p);
        ui.horizontal(|ui| {
            if super::icon_button(ui, p, "重新上传").clicked() {
                self.step = Step::Upload;
            }
            if super::primary_button(ui, p, "下一步：规格调整").clicked() {
                self.step = Step::Spec;
                self.ensure_transform();
            }
        });
        if let Some(err) = &self.error {
            super::divider(ui, p);
            ui.colored_label(p.danger, err);
        }
    }

    fn matte_stage(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} · 拖动鼠标涂抹修补", self.source_name))
                    .size(12.0)
                    .color(p.text_dim),
            );
        });
        let Some(tex) = self.tex.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("正在生成预览…").color(p.text_dim));
            });
            return;
        };
        let size = tex.size_vec2();
        let avail = ui.available_size();
        let scale = (avail.x / size.x).min(avail.y / size.y).min(2.0);
        let draw = size * scale;
        let (rect, resp) = ui.allocate_exact_size(draw, egui::Sense::click_and_drag());
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        // 指针坐标 → 预览图坐标
        let to_preview = |pos: egui::Pos2| -> (f32, f32) {
            (
                (pos.x - rect.left()) / scale,
                (pos.y - rect.top()) / scale,
            )
        };
        if let Some(pos) = resp.interact_pointer_pos() {
            let (px, py) = to_preview(pos);
            if resp.drag_started() {
                self.undo.push(&self.mask);
                self.last_pt = Some((px, py));
            }
            if resp.dragged() || resp.drag_started() {
                let value = if self.erase { 0 } else { 255 };
                let (lx, ly) = self.last_pt.unwrap_or((px, py));
                self.mask_preview
                    .stroke(lx, ly, px, py, self.brush * 0.5, value);
                // 同步到全分辨率蒙版
                let fx = self.mask.w as f32 / self.mask_preview.w.max(1) as f32;
                let fy = self.mask.h as f32 / self.mask_preview.h.max(1) as f32;
                self.mask.stroke(
                    lx * fx,
                    ly * fy,
                    px * fx,
                    py * fy,
                    self.brush * 0.5 * fx,
                    value,
                );
                self.last_pt = Some((px, py));
                self.flat_dirty = true;
                self.refresh_preview(ctx);
            }
        }
        if resp.drag_stopped() {
            self.last_pt = None;
        }
        if self.job.is_some() {
            super::busy_row(ui, p, "正在重新抠图…");
        }
    }

    // ---------- 规格调整 ----------

    fn ensure_transform(&mut self) {
        if self.transform.is_some() {
            return;
        }
        let spec = specs::by_id(&self.spec_id);
        if let (Some(work), _) = (&self.work, &self.mask) {
            self.transform = Some(crop::auto_align(
                &self.mask,
                work.width() as f32,
                work.height() as f32,
                spec.px_w as f32,
                spec.px_h as f32,
                spec,
                self.tilt,
            ));
            self.crop_tex = None;
        }
    }

    fn spec(&self) -> &'static Spec {
        specs::by_id(&self.spec_id)
    }

    /// 全分辨率合成图（规格裁剪源图），按需重建。
    fn ensure_flat(&mut self) {
        if !self.flat_dirty {
            if let Some(flat) = &self.flat {
                if flat.width() > 0 {
                    return;
                }
            }
        }
        if let Some(work) = &self.work {
            self.flat = Some(edit::composite(work, &self.mask, self.bg, self.tilt));
            self.flat_dirty = false;
        }
    }

    fn spec_preview_image(&self) -> Option<RgbaImage> {
        let flat = self.flat.as_ref()?;
        let tf = self.transform.as_ref()?;
        let spec = self.spec();
        Some(crop::render(flat, tf, spec.px_w, spec.px_h))
    }

    /// 取当前证照成品（供排版模块「使用照片成品」）：已裁剪按规格输出，未裁剪返回换底合成图。
    pub fn finished_photo(&mut self) -> Option<(String, RgbaImage)> {
        self.ensure_flat();
        let flat = self.flat.as_ref()?;
        let img = match &self.transform {
            Some(tf) => {
                let spec = self.spec();
                crop::render(flat, tf, spec.px_w, spec.px_h)
            }
            None => flat.clone(),
        };
        let name = if self.source_name.trim().is_empty() {
            "照片成品".to_owned()
        } else {
            format!("{}-成品", self.source_name.trim())
        };
        Some((name, img))
    }

    fn ui_spec(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        self.ensure_flat();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "选择规格");
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for spec in specs::SPECS {
                            let active = spec.id == self.spec_id;
                            let resp = egui::Frame::new()
                                .fill(if active { p.accent_soft } else { p.card })
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    if active { p.accent } else { p.border },
                                ))
                                .corner_radius(egui::CornerRadius::same(crate::theme::radius::SM))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(spec.name)
                                                .size(fs::LABEL)
                                                .strong()
                                                .color(p.text),
                                        );
                                        super::hint(
                                            ui,
                                            p,
                                            &format!(
                                                "{} · {}×{}px · {}DPI",
                                                spec.desc, spec.px_w, spec.px_h, spec.dpi
                                            ),
                                        );
                                    });
                                })
                                .response;
                            let hit = resp.interact(egui::Sense::click());
                            if hit.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if hit.clicked() && !active {
                                self.spec_id = spec.id.to_owned();
                                self.transform = None;
                                self.crop_tex = None;
                                self.ensure_transform();
                            }
                            ui.add_space(4.0);
                        }
                    });
                super::divider(ui, p);
                let spec = self.spec();
                super::hint(
                    ui,
                    p,
                    &format!(
                        "{} · {}×{}mm · {}×{}px · {} DPI",
                        spec.name, spec.mm_w, spec.mm_h, spec.px_w, spec.px_h, spec.dpi
                    ),
                );
                let mut zoom = self
                    .transform
                    .map(|tf| {
                        crop::zoom_percent(
                            tf.scale,
                            self.work.as_ref().map(|w| w.width()).unwrap_or(1) as f32,
                            self.work.as_ref().map(|w| w.height()).unwrap_or(1) as f32,
                            spec.px_w as f32,
                            spec.px_h as f32,
                        )
                    })
                    .unwrap_or(100);
                let zoom_changed = super::slider_row(ui, p, "缩放", |ui| {
                    ui.add(egui::Slider::new(&mut zoom, 100..=500)).changed()
                });
                if zoom_changed {
                    if let (Some(tf), Some(work)) = (self.transform.as_mut(), self.work.as_ref()) {
                        crop::zoom_to(
                            tf,
                            zoom,
                            work.width() as f32,
                            work.height() as f32,
                            spec.px_w as f32,
                            spec.px_h as f32,
                            self.tilt,
                        );
                        self.crop_tex = None;
                    }
                }
                if super::icon_button(ui, p, "重置布局（智能对齐）").clicked() {
                    self.transform = None;
                    self.ensure_transform();
                    self.crop_tex = None;
                }
                super::divider(ui, p);
                if super::icon_button(ui, p, "返回换底").clicked() {
                    self.step = Step::Matte;
                }
                if super::primary_button(ui, p, "下一步：导出").clicked() {
                    self.step = Step::Export;
                    self.prepare_export(ctx);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| self.spec_stage(ui, p, ctx));
        });
        let _ = toast;
    }

    fn spec_stage(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        // 画框变化后重绘
        if self.crop_tex.is_none() {
            if let Some(img) = self.spec_preview_image() {
                set_texture(ctx, &mut self.crop_tex, "photo-crop", &img);
            }
        }
        let Some(tex) = self.crop_tex.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("正在生成裁剪预览…").color(p.text_dim));
            });
            return;
        };
        let size = tex.size_vec2();
        let avail = ui.available_size() - egui::vec2(0.0, 52.0);
        let scale = (avail.x / size.x).min(avail.y / size.y).clamp(0.1, 3.0);
        let draw = size * scale;
        let (rect, resp) = ui.allocate_exact_size(draw, egui::Sense::click_and_drag());
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        // 参考线：头顶 / 眼线 / 下巴
        let spec = self.spec();
        let painter = ui.painter();
        for (frac, color, label, dashed) in [
            (spec.head.top, egui::Color32::from_rgb(255, 90, 90), "头顶线", true),
            (spec.head.eye, egui::Color32::from_rgb(80, 190, 255), "眼线", false),
            (spec.head.chin, egui::Color32::from_rgb(255, 200, 80), "下巴线", true),
        ] {
            let y = rect.top() + rect.height() * frac;
            let stroke = egui::Stroke::new(1.0_f32, color);
            if dashed {
                let mut x = rect.left();
                while x < rect.right() {
                    painter.line_segment(
                        [egui::pos2(x, y), egui::pos2((x + 6.0).min(rect.right()), y)],
                        stroke,
                    );
                    x += 10.0;
                }
            } else {
                painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
            }
            painter.text(
                egui::pos2(rect.left() + 4.0, y - 12.0),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.0),
                color,
            );
        }

        // 拖动平移 / 滚轮缩放
        let spec = self.spec();
        if resp.dragged() {
            let d = resp.drag_delta() / scale;
            if let Some(tf) = self.transform.as_mut() {
                tf.tx += d.x;
                tf.ty += d.y;
                if let Some(work) = &self.work {
                    crop::clamp(
                        tf,
                        work.width() as f32,
                        work.height() as f32,
                        spec.px_w as f32,
                        spec.px_h as f32,
                        self.tilt,
                    );
                }
                self.crop_tex = None;
            }
        }
        if resp.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel.abs() > 0.1 {
                let factor = if wheel > 0.0 { 1.08 } else { 1.0 / 1.08 };
                if let (Some(tf), Some(work)) = (self.transform.as_mut(), self.work.as_ref()) {
                    let pos = resp.hover_pos().unwrap_or(rect.center());
                    let ax = (pos.x - rect.left()) / scale;
                    let ay = (pos.y - rect.top()) / scale;
                    crop::zoom_at(
                        tf,
                        ax,
                        ay,
                        factor,
                        work.width() as f32,
                        work.height() as f32,
                        spec.px_w as f32,
                        spec.px_h as f32,
                        self.tilt,
                    );
                    self.crop_tex = None;
                }
            }
        }
        ui.add_space(6.0);
        super::hint(ui, p, "拖动平移 · 滚轮或滑块缩放 · 参考线用于对齐头顶与下巴");
    }

    // ---------- 导出 ----------

    fn prepare_export(&mut self, ctx: &egui::Context) {
        self.ensure_flat();
        self.crop_tex = None;
        if let Some(img) = self.spec_preview_image() {
            set_texture(ctx, &mut self.crop_tex, "photo-crop", &img);
        }
        self.refresh_sheet(ctx);
    }

    fn build_sheet(&self) -> Option<RgbaImage> {
        let flat = self.flat.as_ref()?;
        let spec = self.spec();
        let cap = layout::sheet_capacity(spec.px_w, spec.px_h, &self.sheet_paper, &Opts::default());
        if cap.capacity == 0 {
            return None;
        }
        let plan = layout::layout_batch(
            spec.px_w,
            spec.px_h,
            cap.capacity,
            &self.sheet_paper,
            &Opts::default(),
        )?;
        let page = plan.pages.first()?;
        let mut out = RgbaImage::from_pixel(plan.width, plan.height, Rgba([255, 255, 255, 255]));
        let cell = imageops::resize(flat, spec.px_w, spec.px_h, imageops::FilterType::Lanczos3);
        for pl in &page.placements {
            imageops::overlay(&mut out, &cell, pl.x as i64, pl.y as i64);
        }
        if self.show_cutlines {
            draw_cutlines(&mut out, &page.placements);
        }
        Some(out)
    }

    fn refresh_sheet(&mut self, ctx: &egui::Context) {
        if let Some(img) = self.build_sheet() {
            set_texture(ctx, &mut self.sheet_tex, "photo-sheet", &img);
        }
    }

    fn ui_export(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        let spec = self.spec();
        let cap = layout::sheet_capacity(
            spec.px_w,
            spec.px_h,
            &self.sheet_paper,
            &Opts::default(),
        );
        ui.horizontal_wrapped(|ui| {
            super::chip(ui, p, &format!("{} {}×{}mm", spec.name, spec.mm_w, spec.mm_h), p.accent);
            super::chip(ui, p, &format!("{}×{}px · {}DPI", spec.px_w, spec.px_h, spec.dpi), p.text_dim);
            super::chip(
                ui,
                p,
                &format!(
                    "{} 可排 {} 张（{}×{}）",
                    layout::paper(&self.sheet_paper).name,
                    cap.capacity,
                    cap.cols,
                    cap.rows
                ),
                p.green,
            );
        });
        super::divider(ui, p);
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "导出设置");
                super::form_row(ui, p, "格式", |ui| {
                    egui::ComboBox::from_id_salt("photo-export-fmt")
                        .width(130.0)
                        .selected_text(match self.export_fmt {
                            Format::Jpeg => "JPG",
                            Format::Png => "PNG",
                            Format::WebP => "WebP",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.export_fmt, Format::Jpeg, "JPG（体积小）");
                            ui.selectable_value(&mut self.export_fmt, Format::Png, "PNG（无损）");
                            ui.selectable_value(&mut self.export_fmt, Format::WebP, "WebP（无损）");
                        });
                });
                if self.export_fmt == Format::Jpeg {
                    super::slider_row(ui, p, "JPEG 质量", |ui| {
                        ui.add(egui::Slider::new(&mut self.quality, 50..=100));
                    });
                }
                super::form_row(ui, p, "排版相纸", |ui| {
                    egui::ComboBox::from_id_salt("photo-export-paper")
                        .width(130.0)
                        .selected_text(layout::paper(&self.sheet_paper).name)
                        .show_ui(ui, |ui| {
                            for paper in layout::PAPERS {
                                ui.selectable_value(
                                    &mut self.sheet_paper,
                                    paper.key.to_owned(),
                                    paper.name,
                                );
                            }
                        });
                });
                if ui.checkbox(&mut self.show_cutlines, "显示裁切线").changed() {
                    self.refresh_sheet(ctx);
                }
                super::divider(ui, p);
                if super::primary_button(ui, p, "保存单张成品照").clicked() {
                    self.save_single(toast, ctx);
                }
                if super::icon_button(ui, p, "保存相纸排版").clicked() {
                    self.save_sheet(toast, ctx);
                }
                super::divider(ui, p);
                if !self.printers_loaded {
                    self.printers_loaded = true;
                    self.printers = crate::printing::printers();
                    if self.printer.is_empty() {
                        self.printer = crate::printing::default_printer();
                    }
                }
                super::form_row(ui, p, "打印机", |ui| {
                    egui::ComboBox::from_id_salt("photo-printer")
                        .width(130.0)
                        .selected_text(if self.printer.is_empty() {
                            "未检测到打印机".to_owned()
                        } else {
                            self.printer.clone()
                        })
                        .show_ui(ui, |ui| {
                            for name in &self.printers {
                                ui.selectable_value(&mut self.printer, name.clone(), name);
                            }
                        });
                });
                super::form_row(ui, p, "份数", |ui| {
                    ui.add(egui::DragValue::new(&mut self.copies).range(1..=99));
                    let can = !self.printer.is_empty();
                    if super::icon_button_enabled(ui, p, can, "打印成品照").clicked() {
                        if let Some(img) = self.spec_preview_image() {
                            match crate::printing::print_image(&img, &self.printer, self.copies) {
                                Ok(()) => toast.show(ctx, ToastKind::Ok, "已发送到打印机"),
                                Err(e) => toast.show(ctx, ToastKind::Err, e),
                            }
                        }
                    }
                });
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "返回调整").clicked() {
                        self.step = Step::Spec;
                    }
                    if super::icon_button(ui, p, "处理新的照片").clicked() {
                        self.step = Step::Upload;
                    }
                });
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                let half = ((ui.available_height() - 56.0) * 0.52).max(120.0);
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "成品预览");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::hint(ui, p, &format!("{}×{}px", spec.px_w, spec.px_h));
                    });
                });
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), half),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| match self.crop_tex.clone() {
                        Some(tex) => {
                            super::figure(ui, p, &tex);
                        }
                        None => super::empty_state(ui, p, "没有成品", "回到规格调整页生成裁剪结果"),
                    },
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "相纸排版预览");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::hint(
                            ui,
                            p,
                            &format!("{} · {} 张/版", layout::paper(&self.sheet_paper).name, cap.capacity),
                        );
                    });
                });
                match self.sheet_tex.clone() {
                    Some(tex) => {
                        super::figure(ui, p, &tex);
                    }
                    None => super::empty_state(ui, p, "暂无排版", "切换相纸后会重新排版"),
                }
            });
        });
    }

    fn save_single(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(img) = self.spec_preview_image() else {
            toast.show(ctx, ToastKind::Err, "还没有裁剪结果");
            return;
        };
        let spec = self.spec();
        let name = format!(
            "{}_{}{}",
            if self.source_name.is_empty() { "证件照" } else { &self.source_name },
            spec.name,
            match self.export_fmt {
                Format::Jpeg => ".jpg",
                Format::Png => ".png",
                Format::WebP => ".webp",
            }
        );
        let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else {
            return;
        };
        match encode::save(&path, &img, self.export_fmt, self.quality, spec.dpi, [255, 255, 255]) {
            Ok(()) => toast.show(ctx, ToastKind::Ok, format!("已保存：{}", path.display())),
            Err(e) => toast.show(ctx, ToastKind::Err, e),
        }
    }

    fn save_sheet(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(img) = self.build_sheet() else {
            toast.show(ctx, ToastKind::Err, "排版失败，请检查相纸与规格");
            return;
        };
        let spec = self.spec();
        let ext = match self.export_fmt {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::WebP => "webp",
        };
        let name = format!(
            "{}_{}_{}排版.{ext}",
            if self.source_name.is_empty() { "证件照" } else { &self.source_name },
            spec.name,
            layout::paper(&self.sheet_paper).name
        );
        let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else {
            return;
        };
        match encode::save(&path, &img, self.export_fmt, self.quality, spec.dpi, [255, 255, 255]) {
            Ok(()) => toast.show(ctx, ToastKind::Ok, format!("已保存：{}", path.display())),
            Err(e) => toast.show(ctx, ToastKind::Err, e),
        }
    }

    // ==================== 图片转换 ====================

    fn ui_convert(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "转换设置");
                if super::primary_button(ui, p, "选择图片…").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                        .pick_files()
                    {
                        self.convert_items = pick_items(files);
                        self.batch_rows.clear();
                        self.batch_note.clear();
                        self.thumbs.clear();
                    }
                }
                super::hint(ui, p, &format!("已选择 {} 张", self.convert_items.len()));
                super::divider(ui, p);
                super::form_row(ui, p, "目标格式", |ui| {
                    egui::ComboBox::from_id_salt("photo-conv-fmt")
                        .width(150.0)
                        .selected_text(match self.convert_fmt {
                            ConvFmt::Jpeg => "JPG",
                            ConvFmt::Png => "PNG",
                            ConvFmt::Webp => "WebP",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.convert_fmt,
                                ConvFmt::Jpeg,
                                "JPG（体积小，通用）",
                            );
                            ui.selectable_value(
                                &mut self.convert_fmt,
                                ConvFmt::Png,
                                "PNG（无损，保留透明）",
                            );
                            ui.selectable_value(
                                &mut self.convert_fmt,
                                ConvFmt::Webp,
                                "WebP（无损，保留透明）",
                            );
                        });
                });
                if self.convert_fmt != ConvFmt::Png {
                    super::slider_row(ui, p, "质量", |ui| {
                        ui.add(egui::Slider::new(&mut self.convert_quality, 50..=100));
                    });
                }
                super::form_row(ui, p, "透明填充", |ui| {
                    let mut bg = egui::Color32::from_rgb(
                        self.convert_bg[0],
                        self.convert_bg[1],
                        self.convert_bg[2],
                    );
                    if ui.color_edit_button_srgba(&mut bg).changed() {
                        self.convert_bg = [bg.r(), bg.g(), bg.b()];
                    }
                });
                super::hint(ui, p, "转 JPG 时透明背景填充所选颜色；输出沿用原文件名");
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.convert_items.clear();
                        self.batch_rows.clear();
                        self.thumbs.clear();
                    }
                    let can = !self.convert_items.is_empty() && self.job.is_none();
                    if super::primary_button_enabled(ui, p, can, "开始转换").clicked() {
                        self.run_convert(toast, ctx);
                    }
                });
                if !self.batch_note.is_empty() {
                    super::hint(ui, p, &self.batch_note);
                }
                if self.job.is_some() {
                    super::busy_row(ui, p, "处理中…");
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "待转换图片");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::chip(
                            ui,
                            p,
                            &format!("{} 张", self.convert_items.len()),
                            if self.convert_items.is_empty() { p.text_dim } else { p.accent },
                        );
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.convert_items.is_empty() {
                            super::empty_state(ui, p, "尚未选择图片", "在左侧选择要转换的图片");
                        } else {
                            super::table(
                                ui,
                                p,
                                &["缩略图", "序号", "文件名", "尺寸", "大小"],
                                self.convert_items.len(),
                                |ui, i| {
                                    let item = &self.convert_items[i];
                                    let tex = self.thumbs.get_at(ctx, &item.path, i);
                                    super::thumb_cell(ui, p, tex);
                                    super::cell_dim(ui, p, format!("{:02}", i + 1));
                                    super::cell(ui, p, super::elide(&name_of(&item.path), 28));
                                    super::cell_dim(
                                        ui,
                                        p,
                                        format!("{}×{}", item.w, item.h),
                                    );
                                    super::cell_dim(ui, p, fmt_size(item.bytes));
                                },
                            );
                        }
                        if !self.batch_rows.is_empty() {
                            ui.add_space(10.0);
                            super::divider(ui, p);
                            super::section_title(ui, p, "转换结果");
                            super::table(
                                ui,
                                p,
                                &["文件名", "原大小", "新大小"],
                                self.batch_rows.len(),
                                |ui, i| {
                                    let row = &self.batch_rows[i];
                                    super::cell(ui, p, super::elide(&row.name, 30));
                                    super::cell_dim(ui, p, fmt_size(row.before));
                                    super::cell_dim(ui, p, fmt_size(row.after));
                                },
                            );
                        }
                    });
            });
        });
    }

    fn run_convert(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let items: Vec<(PathBuf, String)> = self
            .convert_items
            .iter()
            .map(|i| {
                let stem = i
                    .path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                let ext = self.convert_fmt.ext();
                (i.path.clone(), format!("{stem}.{ext}"))
            })
            .collect();
        let fmt = self.convert_fmt;
        let quality = self.convert_quality;
        let bg = self.convert_bg;
        let now = now_secs();
        self.batch_note.clear();
        self.job = Some(Job::spawn("图片转换", now, move || {
            let mut rows = Vec::new();
            for (src, out_name) in items {
                let before = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
                let img = match encode::load(&src) {
                    Ok(i) => i,
                    Err(e) => return JobOutcome::Batch(Err(e)),
                };
                let out = dir.join(&out_name);
                let result = match fmt {
                    ConvFmt::Jpeg => encode::save(&out, &img, Format::Jpeg, quality, 300, bg),
                    ConvFmt::Png => encode::save(&out, &img, Format::Png, quality, 300, bg),
                    ConvFmt::Webp => encode::save(&out, &img, Format::WebP, quality, 300, bg),
                };
                if let Err(e) = result {
                    return JobOutcome::Batch(Err(e));
                }
                let after = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                rows.push(BatchRow {
                    name: out_name,
                    before,
                    after,
                });
            }
            JobOutcome::Batch(Ok(rows))
        }));
        let _ = toast;
        let _ = ctx;
    }

    // ==================== 图片压缩 ====================

    fn ui_compress(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "压缩设置");
                if super::primary_button(ui, p, "选择图片…").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                        .pick_files()
                    {
                        self.compress_items = pick_items(files);
                        self.batch_rows.clear();
                        self.batch_note.clear();
                        self.thumbs.clear();
                    }
                }
                super::hint(ui, p, &format!("已选择 {} 张", self.compress_items.len()));
                super::divider(ui, p);
                super::form_row(ui, p, "输出格式", |ui| {
                    egui::ComboBox::from_id_salt("photo-cmp-fmt")
                        .width(150.0)
                        .selected_text(match self.compress_fmt {
                            CmpFmt::Keep => "保持原格式",
                            CmpFmt::Jpeg => "统一转 JPG",
                            CmpFmt::Png => "统一转 PNG",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.compress_fmt, CmpFmt::Keep, "保持原格式");
                            ui.selectable_value(
                                &mut self.compress_fmt,
                                CmpFmt::Jpeg,
                                "统一转 JPG（体积小）",
                            );
                            ui.selectable_value(&mut self.compress_fmt, CmpFmt::Png, "统一转 PNG");
                        });
                });
                super::slider_row(ui, p, "质量", |ui| {
                    ui.add(egui::Slider::new(&mut self.compress_quality, 50..=100));
                });
                super::form_row(ui, p, "最长边", |ui| {
                    egui::ComboBox::from_id_salt("photo-cmp-edge")
                        .width(150.0)
                        .selected_text(match self.compress_edge {
                            0 => "不限制".to_owned(),
                            n => format!("{n}px"),
                        })
                        .show_ui(ui, |ui| {
                            for (v, label) in [
                                (0u32, "不限制（保持原尺寸）"),
                                (3840, "4K（3840px）"),
                                (2560, "2K（2560px）"),
                                (1920, "1080P（1920px）"),
                                (1280, "720P（1280px）"),
                            ] {
                                ui.selectable_value(&mut self.compress_edge, v, label);
                            }
                        });
                });
                super::hint(ui, p, "缩放仅在超限时等比缩小、绝不放大");
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.compress_items.clear();
                        self.batch_rows.clear();
                        self.thumbs.clear();
                    }
                    let can = !self.compress_items.is_empty() && self.job.is_none();
                    if super::primary_button_enabled(ui, p, can, "开始压缩").clicked() {
                        self.run_compress(toast, ctx);
                    }
                });
                if !self.batch_note.is_empty() {
                    super::hint(ui, p, &self.batch_note);
                }
                if self.job.is_some() {
                    super::busy_row(ui, p, "处理中…");
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "待压缩图片");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::chip(
                            ui,
                            p,
                            &format!("{} 张", self.compress_items.len()),
                            if self.compress_items.is_empty() { p.text_dim } else { p.accent },
                        );
                    });
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.compress_items.is_empty() {
                            super::empty_state(ui, p, "尚未选择图片", "在左侧选择要压缩的图片");
                        } else {
                            super::table(
                                ui,
                                p,
                                &["缩略图", "序号", "文件名", "原尺寸", "原大小"],
                                self.compress_items.len(),
                                |ui, i| {
                                    let item = &self.compress_items[i];
                                    let tex = self.thumbs.get_at(ctx, &item.path, i);
                                    super::thumb_cell(ui, p, tex);
                                    super::cell_dim(ui, p, format!("{:02}", i + 1));
                                    super::cell(ui, p, super::elide(&name_of(&item.path), 28));
                                    super::cell_dim(ui, p, format!("{}×{}", item.w, item.h));
                                    super::cell_dim(ui, p, fmt_size(item.bytes));
                                },
                            );
                        }
                        if !self.batch_rows.is_empty() {
                            ui.add_space(10.0);
                            super::divider(ui, p);
                            super::section_title(ui, p, "压缩结果");
                            super::table(
                                ui,
                                p,
                                &["文件名", "原大小", "压缩后"],
                                self.batch_rows.len(),
                                |ui, i| {
                                    let row = &self.batch_rows[i];
                                    super::cell(ui, p, super::elide(&row.name, 30));
                                    super::cell_dim(ui, p, fmt_size(row.before));
                                    super::cell_dim(ui, p, fmt_size(row.after));
                                },
                            );
                        }
                    });
            });
        });
    }

    fn run_compress(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let items: Vec<PathBuf> = self.compress_items.iter().map(|i| i.path.clone()).collect();
        let fmt = self.compress_fmt;
        let quality = self.compress_quality;
        let edge = self.compress_edge;
        let now = now_secs();
        self.batch_note.clear();
        self.job = Some(Job::spawn("图片压缩", now, move || {
            let mut rows = Vec::new();
            for src in items {
                let before = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
                let img = match encode::load(&src) {
                    Ok(i) => i,
                    Err(e) => return JobOutcome::Batch(Err(e)),
                };
                let img = if edge > 0 {
                    encode::limit_edge(&img, edge)
                } else {
                    img
                };
                let ext = src
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let (out_fmt, out_ext) = match fmt {
                    CmpFmt::Keep => {
                        if ext == "png" {
                            (Format::Png, "png")
                        } else if ext == "webp" {
                            (Format::WebP, "webp")
                        } else {
                            (Format::Jpeg, "jpg")
                        }
                    }
                    CmpFmt::Jpeg => (Format::Jpeg, "jpg"),
                    CmpFmt::Png => (Format::Png, "png"),
                };
                let stem = src
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                let out_name = format!("{stem}.{out_ext}");
                let out = dir.join(&out_name);
                let result = encode::save(&out, &img, out_fmt, quality, 300, [255, 255, 255]);
                if let Err(e) = result {
                    return JobOutcome::Batch(Err(e));
                }
                let after = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                rows.push(BatchRow {
                    name: out_name,
                    before,
                    after,
                });
            }
            JobOutcome::Batch(Ok(rows))
        }));
        let _ = toast;
        let _ = ctx;
    }

    // ==================== 图片合成 ====================

    fn ui_compose(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "合成设置");
                if super::primary_button(ui, p, "选择图片…").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                        .pick_files()
                    {
                        self.compose_items = pick_items(files);
                        self.compose_image = None;
                        self.compose_tex = None;
                    }
                }
                super::hint(ui, p, &format!("已选择 {} 张", self.compose_items.len()));
                super::divider(ui, p);
                super::form_row(ui, p, "拼接方式", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.compose_mode, Mode::Horizontal, "横向");
                        ui.selectable_value(&mut self.compose_mode, Mode::Vertical, "纵向");
                        ui.selectable_value(&mut self.compose_mode, Mode::Grid, "网格");
                    });
                });
                if self.compose_mode == Mode::Grid {
                    super::form_row(ui, p, "列数", |ui| {
                        egui::ComboBox::from_id_salt("photo-compose-cols")
                            .width(90.0)
                            .selected_text(format!("{} 列", self.compose_cols))
                            .show_ui(ui, |ui| {
                                for n in 2..=5u32 {
                                    ui.selectable_value(
                                        &mut self.compose_cols,
                                        n,
                                        format!("{n} 列"),
                                    );
                                }
                            });
                    });
                }
                super::slider_row(ui, p, "间距", |ui| {
                    ui.add(egui::Slider::new(&mut self.compose_gap, 0..=60).suffix(" px"));
                });
                super::form_row(ui, p, "背景颜色", |ui| {
                    let mut bg = egui::Color32::from_rgb(
                        self.compose_bg[0],
                        self.compose_bg[1],
                        self.compose_bg[2],
                    );
                    if ui.color_edit_button_srgba(&mut bg).changed() {
                        self.compose_bg = [bg.r(), bg.g(), bg.b()];
                    }
                });
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.compose_items.clear();
                        self.compose_image = None;
                        self.compose_tex = None;
                    }
                    let can = !self.compose_items.is_empty();
                    if super::primary_button_enabled(ui, p, can, "生成并保存").clicked() {
                        self.save_compose(toast, ctx);
                    }
                });
                super::hint(ui, p, "合成结果以 PNG 无损保存");
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "合成预览");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(img) = &self.compose_image {
                            super::chip(
                                ui,
                                p,
                                &format!("{}×{}px", img.width(), img.height()),
                                p.text_dim,
                            );
                        }
                    });
                });
                ui.add_space(4.0);
                if self.compose_items.is_empty() {
                    super::empty_state(ui, p, "暂无预览", "选择图片后会自动生成合成预览");
                    return;
                }
                self.ensure_compose_preview(ctx);
                match self.compose_tex.clone() {
                    Some(tex) => {
                        super::figure(ui, p, &tex);
                    }
                    None => super::empty_state(ui, p, "暂无预览", "请检查所选图片"),
                }
            });
        });
    }

    fn ensure_compose_preview(&mut self, ctx: &egui::Context) {
        if self.compose_tex.is_some() || self.compose_items.is_empty() {
            return;
        }
        let mut images = Vec::new();
        for item in &self.compose_items {
            if let Ok(img) = encode::load(&item.path) {
                images.push(img);
            }
        }
        if images.is_empty() {
            return;
        }
        let cols = if self.compose_mode == Mode::Grid {
            Some(self.compose_cols)
        } else {
            None
        };
        if let Some(out) = edit::compose_images(&images, self.compose_mode, cols, self.compose_gap, self.compose_bg)
        {
            let preview = encode::limit_edge(&out, 1400);
            set_texture(ctx, &mut self.compose_tex, "photo-compose", &preview);
            self.compose_image = Some(out);
        }
    }

    fn save_compose(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        // 重新按当前参数生成，确保保存的是最新设置
        self.compose_tex = None;
        self.compose_image = None;
        self.ensure_compose_preview(ctx);
        let Some(img) = self.compose_image.clone() else {
            toast.show(ctx, ToastKind::Err, "合成失败：请检查所选图片");
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("合成图片.png")
            .save_file()
        else {
            return;
        };
        match encode::save(&path, &img, Format::Png, 100, 300, [255, 255, 255]) {
            Ok(()) => toast.show(ctx, ToastKind::Ok, format!("已保存：{}", path.display())),
            Err(e) => toast.show(ctx, ToastKind::Err, e),
        }
    }
}

// ==================== 公共小工具 ====================

/// 对外暴露的纹理上传（排版等模块复用）。
pub fn set_texture_public(
    ctx: &egui::Context,
    slot: &mut Option<egui::TextureHandle>,
    name: &str,
    img: &RgbaImage,
) {
    set_texture(ctx, slot, name, img);
}

fn set_texture(
    ctx: &egui::Context,
    slot: &mut Option<egui::TextureHandle>,
    name: &str,
    img: &RgbaImage,
) {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    match slot {
        Some(tex) => tex.set(color, egui::TextureOptions::LINEAR),
        None => {
            *slot = Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR));
        }
    }
}

/// 把全分辨率蒙版降采样到预览尺寸。
fn downscale_mask(full: &Mask, like: &Mask) -> Mask {
    let gray = full.to_gray();
    let resized = imageops::resize(&gray, like.w.max(1), like.h.max(1), imageops::FilterType::Triangle);
    Mask::from_gray(&resized)
}

fn pick_items(files: Vec<PathBuf>) -> Vec<PickItem> {
    files
        .into_iter()
        .map(|path| {
            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let (w, h) = image::ImageReader::open(&path)
                .ok()
                .and_then(|r| r.with_guessed_format().ok())
                .and_then(|r| r.into_dimensions().ok())
                .unwrap_or((0, 0));
            PickItem { path, w, h, bytes }
        })
        .collect()
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn fmt_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

/// WebP 保存（image crate 仅支持无损编码）。
#[allow(dead_code)]
fn save_webp(path: &std::path::Path, img: &RgbaImage, quality: u8) -> Result<(), String> {
    let _ = quality;
    encode::save(path, img, Format::WebP, 100, 300, [255, 255, 255])
}

/// 在相纸排版图上绘制每张照片的裁切框（1px 灰线，与 Electron 版一致）。
fn draw_cutlines(out: &mut RgbaImage, placements: &[layout::Placement]) {
    let color = Rgba([120, 120, 120, 255]);
    let (ow, oh) = out.dimensions();
    for pl in placements {
        let x0 = pl.x.max(0) as i64;
        let y0 = pl.y.max(0) as i64;
        let x1 = (pl.x + pl.w as i32 - 1).min(ow as i32 - 1) as i64;
        let y1 = (pl.y + pl.h as i32 - 1).min(oh as i32 - 1) as i64;
        if x0 > x1 || y0 > y1 {
            continue;
        }
        for x in x0..=x1 {
            out.put_pixel(x as u32, y0 as u32, color);
            out.put_pixel(x as u32, y1 as u32, color);
        }
        for y in y0..=y1 {
            out.put_pixel(x0 as u32, y as u32, color);
            out.put_pixel(x1 as u32, y as u32, color);
        }
    }
}

fn fmt_key(f: Format) -> &'static str {
    match f {
        Format::Jpeg => "jpg",
        Format::Png => "png",
        Format::WebP => "webp",
    }
}

fn hex_color(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() < 6 || !s.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}