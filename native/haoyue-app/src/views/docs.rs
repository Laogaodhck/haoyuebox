//! 文档工具：文字识别（OCR）、PDF 工具、文档转换、文档水印、阅读与打印。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use haoyue_core::encode::{self, Format};

use crate::app::{Toast, ToastKind};
use crate::ocr::{self, Ocr};
use crate::task::{now_secs, Job};
use crate::theme::{fs, Palette};

pub const TABS: &[&str] = &["文字识别", "PDF 工具", "文档转换", "文档水印", "PDF 阅读", "文档打印"];

pub struct DocsView {
    pub tab: usize,
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    // OCR
    ocr_files: Vec<PathBuf>,
    ocr_lang: usize,
    ocr_enhance: bool,
    /// 结果模式：0 智能排版（表格还原），1 纯文本
    ocr_mode: usize,
    ocr_text: String,
    ocr_job: Option<Job<Result<(String, usize, bool), String>>>,
    ocr_cancel: Arc<AtomicBool>,
    ocr_note: String,
    /// 按需下载 OCR 引擎（约 40 MB）状态
    ocr_engine_loading: bool,
    ocr_engine_rx: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    // PDF
    pdf_files: Vec<PathBuf>,
    pdf_pages: String,
    pdf_quality: u8,
    pdf_note: String,
    pdf_job: Option<Job<Result<String, String>>>,
    /// 拆分输出形式：0 合并提取为一个 PDF / 1 每页单独 PDF / 2 每 N 页一个 PDF
    pdf_split_mode: usize,
    /// 拆分模式 2 的每份页数
    pdf_split_every: u32,
    // 转换
    conv_files: Vec<PathBuf>,
    conv_dpi: u32,
    conv_mode: usize,
    conv_pages: String,
    conv_out_dir: String,
    conv_note: String,
    conv_job: Option<Job<Result<String, String>>>,
    conv_file_note: String,
    /// 图片 → PDF 输出：0 合并为一个 / 1 每张单独一个
    conv_img_output: usize,
    /// 图片 → PDF 使用 A4 适印纸张
    conv_a4: bool,
    /// PDF → 图片格式：0 PNG / 1 JPG
    conv_img_fmt: usize,
    /// JPG 质量
    conv_jpg_quality: u8,
    // 阅读与打印
    reader_printer: String,
    reader_printers: Vec<String>,
    reader_copies: u32,
    reader_duplex: usize,
    /// 打印队列（勾选 / 排序 / 合并打印）
    print_files: Vec<PathBuf>,
    print_checked: Vec<bool>,
    print_pages: Vec<Option<u32>>,
    /// 打印模式：0 列队打印（每个文件独立任务），1 合并打印
    print_mode: usize,
    // PDF 阅读器
    read_doc: Option<PathBuf>,
    read_total: usize,
    /// 当前页（0 基）
    read_page: usize,
    /// 缩放倍数（1.0 = 100%）
    read_zoom: f32,
    read_tex: Option<egui::TextureHandle>,
    /// 当前纹理对应的（页, 缩放%）键
    read_key: Option<(usize, u32)>,
    read_pending: Option<(usize, u32)>,
    read_rx: Option<std::sync::mpsc::Receiver<((usize, u32), Result<image::RgbaImage, String>)>>,
    read_note: String,
    // 水印
    wm_files: Vec<PathBuf>,
    wm_text: String,
    wm_size: u32,
    wm_opacity: u8,
    wm_color: [u8; 3],
    wm_pos: usize,
    wm_note: String,
    wm_job: Option<Job<Result<String, String>>>,
    /// 水印模式：0 文字 / 1 图片
    wm_mode: usize,
    /// 图片水印源文件
    wm_image: Option<PathBuf>,
    /// 旋转角度（度）
    wm_rotate: f32,
    /// 平铺列数
    wm_cols: usize,
    /// 图片水印缩放百分比
    wm_scale_pct: u32,
    /// 预览缓存键与纹理
    wm_preview_key: String,
    wm_preview_tex: Option<egui::TextureHandle>,
}

impl Default for DocsView {
    fn default() -> Self {
        Self {
            tab: 0,
            pane_width: 360.0,
            ocr_files: Vec::new(),
            ocr_lang: 0,
            ocr_enhance: true,
            ocr_mode: 0,
            ocr_text: String::new(),
            ocr_job: None,
            ocr_cancel: Arc::new(AtomicBool::new(false)),
            ocr_note: String::new(),
            ocr_engine_loading: false,
            ocr_engine_rx: None,
            pdf_files: Vec::new(),
            pdf_pages: "1-".to_owned(),
            pdf_quality: 70,
            pdf_note: String::new(),
            pdf_job: None,
            pdf_split_mode: 0,
            pdf_split_every: 2,
            conv_files: Vec::new(),
            conv_dpi: 300,
            conv_mode: 0,
            conv_pages: "1-".to_owned(),
            conv_out_dir: String::new(),
            conv_note: String::new(),
            conv_job: None,
            conv_file_note: String::new(),
            conv_img_output: 0,
            conv_a4: false,
            conv_img_fmt: 0,
            conv_jpg_quality: 92,
            reader_printer: String::new(),
            reader_printers: Vec::new(),
            reader_copies: 1,
            reader_duplex: 0,
            print_files: Vec::new(),
            print_checked: Vec::new(),
            print_pages: Vec::new(),
            print_mode: 0,
            read_doc: None,
            read_total: 0,
            read_page: 0,
            read_zoom: 1.0,
            read_tex: None,
            read_key: None,
            read_pending: None,
            read_rx: None,
            read_note: String::new(),
            wm_files: Vec::new(),
            wm_text: "内部资料".to_owned(),
            wm_size: 8,
            wm_opacity: 45,
            wm_color: [120, 120, 120],
            wm_pos: 4,
            wm_note: String::new(),
            wm_job: None,
            wm_mode: 0,
            wm_image: None,
            wm_rotate: 0.0,
            wm_cols: 4,
            wm_scale_pct: 25,
            wm_preview_key: String::new(),
            wm_preview_tex: None,
        }
    }
}

impl DocsView {
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        self.poll(toast, ctx);
        super::panel(ui, p, |ui| {
            super::page_header(ui, p, "文档工具", "文字识别 · PDF 工具 · 转换与水印 · 文档打印");
            super::subnav(ui, p, TABS, &mut self.tab);
            super::divider(ui, p);
            match self.tab {
                0 => self.ui_ocr(ui, p, toast, ctx),
                1 => self.ui_pdf(ui, p, toast, ctx),
                2 => self.ui_convert(ui, p, toast, ctx),
                3 => self.ui_watermark(ui, p, toast, ctx),
                4 => self.ui_read_pdf(ui, p, toast, ctx),
                _ => self.ui_reader(ui, p, toast, ctx),
            }
        });
    }

    fn poll(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let mut busy = false;
        if let Some(mut job) = self.ocr_job.take() {
            match job.poll() {
                Some(Ok((text, count, cancelled))) => {
                    self.ocr_text = text;
                    if cancelled {
                        self.ocr_note = format!("已取消识别（已完成 {count} 个文件/页）");
                        toast.show(ctx, ToastKind::Info, "已取消识别");
                    } else {
                        self.ocr_note = format!("识别完成：{count} 个文件/页");
                        toast.show(ctx, ToastKind::Ok, "识别完成");
                    }
                }
                Some(Err(e)) => {
                    self.ocr_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
                None => {
                    busy = true;
                    self.ocr_job = Some(job);
                }
            }
        }
        if let Some(rx) = &self.read_rx {
            match rx.try_recv() {
                Ok((key, Ok(img))) => {
                    self.read_rx = None;
                    self.read_pending = None;
                    let cur = (self.read_page, (self.read_zoom * 100.0).round() as u32);
                    if key == cur {
                        self.read_key = Some(key);
                        let color = egui::ColorImage::from_rgba_unmultiplied(
                            [img.width() as usize, img.height() as usize],
                            img.as_raw(),
                        );
                        self.read_tex = Some(ctx.load_texture(
                            "pdf-reader",
                            color,
                            egui::TextureOptions::LINEAR,
                        ));
                        self.read_note.clear();
                    }
                }
                Ok((_, Err(e))) => {
                    self.read_rx = None;
                    self.read_pending = None;
                    self.read_note = format!("渲染失败：{e}");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    busy = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.read_rx = None;
                    self.read_pending = None;
                    self.read_note = "渲染线程异常退出".to_owned();
                }
            }
        }
        if let Some(rx) = &self.ocr_engine_rx {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.ocr_engine_loading = false;
                    self.ocr_engine_rx = None;
                    self.ocr_note = "OCR 引擎已下载并安装完成，可开始识别".to_owned();
                    toast.show(ctx, ToastKind::Ok, "OCR 引擎安装完成");
                }
                Ok(Err(e)) => {
                    self.ocr_engine_loading = false;
                    self.ocr_engine_rx = None;
                    self.ocr_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    busy = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ocr_engine_loading = false;
                    self.ocr_engine_rx = None;
                    self.ocr_note = "OCR 引擎安装线程异常退出".to_owned();
                }
            }
        }
        if let Some(mut job) = self.pdf_job.take() {
            match job.poll() {
                Some(Ok(msg)) => {
                    self.pdf_note = msg;
                    toast.show(ctx, ToastKind::Ok, "PDF 处理完成");
                }
                Some(Err(e)) => {
                    self.pdf_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
                None => {
                    busy = true;
                    self.pdf_job = Some(job);
                }
            }
        }
        if let Some(mut job) = self.wm_job.take() {
            match job.poll() {
                Some(Ok(msg)) => {
                    self.wm_note = msg;
                    toast.show(ctx, ToastKind::Ok, "水印完成");
                }
                Some(Err(e)) => {
                    self.wm_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
                None => {
                    busy = true;
                    self.wm_job = Some(job);
                }
            }
        }
        if let Some(mut job) = self.conv_job.take() {
            match job.poll() {
                Some(Ok(msg)) => {
                    self.conv_note = msg;
                    toast.show(ctx, ToastKind::Ok, "转换完成");
                }
                Some(Err(e)) => {
                    self.conv_note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
                None => {
                    busy = true;
                    self.conv_job = Some(job);
                }
            }
        }
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    // ---------- 文字识别 ----------

    fn ui_ocr(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "识别设置");
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "选择图片 / PDF…").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("图片 / PDF", &["pdf", "jpg", "jpeg", "png", "webp", "bmp"])
                            .pick_files()
                        {
                            self.ocr_files = files;
                        }
                    }
                    if super::icon_button(ui, p, "选择文件夹…").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            let mut list: Vec<PathBuf> = std::fs::read_dir(&dir)
                                .into_iter()
                                .flatten()
                                .flatten()
                                .map(|e| e.path())
                                .filter(|p| {
                                    p.is_file()
                                        && matches!(
                                            p.extension()
                                                .map(|e| {
                                                    e.to_string_lossy().to_ascii_lowercase()
                                                })
                                                .unwrap_or_default()
                                                .as_str(),
                                            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "pdf"
                                        )
                                })
                                .collect();
                            list.sort();
                            self.ocr_files = list;
                        }
                    }
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.ocr_files.clear();
                        self.ocr_text.clear();
                    }
                });
                super::hint(ui, p, &format!("已选择 {} 个文件（图片 / PDF 扫描件）", self.ocr_files.len()));
                super::form_row(ui, p, "语言", |ui| {
                    ui.selectable_value(&mut self.ocr_lang, 0, "中文+英文");
                    ui.selectable_value(&mut self.ocr_lang, 2, "仅中文");
                    ui.selectable_value(&mut self.ocr_lang, 1, "英文");
                });
                super::divider(ui, p);
                if !ocr::available() {
                    super::chip(ui, p, "OCR 引擎未安装", p.warn);
                    if super::icon_button_enabled(
                        ui,
                        p,
                        !self.ocr_engine_loading,
                        "下载 OCR 引擎（约 40 MB）",
                    )
                    .clicked()
                    {
                        self.start_engine_install(ctx);
                    }
                    super::hint(
                        ui,
                        p,
                        "下载到用户数据目录，安装后离线可用、升级保留；也可把 Umi-OCR 的 umi-ocr 目录放到程序资源的 bin/ 下",
                    );
                    if self.ocr_engine_loading {
                        super::busy_row(ui, p, "正在下载并解压 OCR 引擎（约 40 MB）…");
                    }
                } else {
                    let label = if crate::ocr::downloaded_available() {
                        "OCR 引擎已就绪（已下载）"
                    } else {
                        "OCR 引擎已就绪（随包）"
                    };
                    super::chip(ui, p, label, p.green);
                }
                super::divider(ui, p);
                super::form_row(ui, p, "结果模式", |ui| {
                    egui::ComboBox::from_id_salt("ocr-mode")
                        .width(150.0)
                        .selected_text(
                            ["智能排版（表格还原）", "纯文本"][self.ocr_mode.min(1)],
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.ocr_mode, 0, "智能排版（表格还原）");
                            ui.selectable_value(&mut self.ocr_mode, 1, "纯文本");
                        });
                });
                ui.checkbox(&mut self.ocr_enhance, "自动图像增强（纠偏 / 低光照 / 锐化）");
                super::hint(
                    ui,
                    p,
                    "智能排版按坐标还原行/列与段落间距，表格列以制表符分隔（导出 Excel 时自动分列）",
                );
                super::divider(ui, p);
                let can = !self.ocr_files.is_empty()
                    && self.ocr_job.is_none()
                    && ocr::available()
                    && !self.ocr_engine_loading;
                if super::primary_button_enabled(ui, p, can, "开始识别").clicked() {
                    self.start_ocr(toast, ctx);
                }
                if self.ocr_job.is_some() {
                    if super::icon_button(ui, p, "取消识别").clicked() {
                        self.ocr_cancel.store(true, Ordering::Relaxed);
                        self.ocr_note = "正在取消…".to_owned();
                    }
                }
                super::toolbar(ui, |ui| {
                    if super::icon_button_enabled(ui, p, !self.ocr_text.is_empty(), "复制文本")
                        .clicked()
                    {
                        ctx.copy_text(self.ocr_text.clone());
                        toast.show(ctx, ToastKind::Ok, "已复制到剪贴板");
                    }
                    if super::icon_button_enabled(ui, p, !self.ocr_text.is_empty(), "保存为 TXT")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("识别结果.txt")
                            .save_file()
                        {
                            match std::fs::write(&path, &self.ocr_text) {
                                Ok(()) => toast.show(ctx, ToastKind::Ok, "已保存"),
                                Err(e) => toast.show(ctx, ToastKind::Err, e.to_string()),
                            }
                        }
                    }
                    if super::icon_button_enabled(ui, p, !self.ocr_text.is_empty(), "导出 DOCX")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Word 文档", &["docx"])
                            .set_file_name("识别结果.docx")
                            .save_file()
                        {
                            match std::fs::write(&path, crate::office::text_docx(&self.ocr_text)) {
                                Ok(()) => toast.show(ctx, ToastKind::Ok, "已导出 DOCX"),
                                Err(e) => toast.show(ctx, ToastKind::Err, e.to_string()),
                            }
                        }
                    }
                    if super::icon_button_enabled(ui, p, !self.ocr_text.is_empty(), "导出 Excel")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Excel 工作簿", &["xlsx"])
                            .set_file_name("识别结果.xlsx")
                            .save_file()
                        {
                            match std::fs::write(&path, crate::office::text_xlsx(&self.ocr_text)) {
                                Ok(()) => toast.show(ctx, ToastKind::Ok, "已导出 Excel"),
                                Err(e) => toast.show(ctx, ToastKind::Err, e.to_string()),
                            }
                        }
                    }
                });
                if self.ocr_job.is_some() {
                    super::busy_row(ui, p, "正在启动 OCR 引擎并识别（首次较慢）…");
                }
                if !self.ocr_note.is_empty() {
                    super::hint(ui, p, &self.ocr_note);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "识别结果");
                super::hint(ui, p, "结果可直接编辑，再复制或导出为 TXT / DOCX / Excel");
                ui.add_space(6.0);
                let h = (ui.available_height() - 8.0).max(220.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_sized(
                            [ui.available_width(), h - 4.0],
                            egui::TextEdit::multiline(&mut self.ocr_text)
                                .desired_width(f32::INFINITY)
                                .background_color(p.canvas)
                                .hint_text("识别结果会显示在这里，可直接编辑"),
                        );
                    });
            });
        });
    }

    fn start_ocr(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let files = self.ocr_files.clone();
        let lang = if self.ocr_lang == 1 { "en" } else { "ch" };
        let enhance = self.ocr_enhance;
        let smart = self.ocr_mode == 0;
        let cancel = self.ocr_cancel.clone();
        cancel.store(false, Ordering::Relaxed);
        let now = now_secs();
        self.ocr_job = Some(Job::spawn("文字识别", now, move || {
            let mut engine = Ocr::start(lang)?;
            let mut out = String::new();
            let mut count = 0usize;
            let mut cancelled = false;
            'files: for path in files {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    break;
                }
                let fname = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let mut pages: Vec<(String, image::RgbaImage)> = Vec::new();
                if ext == "pdf" {
                    let rendered = crate::pdf_render::render_pdf(&path, 200, None)
                        .map_err(|e| format!("{fname}：{e}"))?;
                    for (i, img) in rendered.into_iter().enumerate() {
                        pages.push((format!("{fname} 第{}页", i + 1), img));
                    }
                } else {
                    let img = image::ImageReader::open(&path)
                        .map_err(|e| format!("打开图片失败：{e}"))?
                        .with_guessed_format()
                        .map_err(|e| format!("识别格式失败：{e}"))?
                        .decode()
                        .map_err(|e| format!("解码失败：{e}"))?
                        .to_rgba8();
                    pages.push((fname.clone(), img));
                }
                for (label, img) in pages {
                    if cancel.load(Ordering::Relaxed) {
                        cancelled = true;
                        break 'files;
                    }
                    let img = if enhance {
                        crate::ocr_enhance::enhance(&img)
                    } else {
                        img
                    };
                    let mut buf = std::io::Cursor::new(Vec::new());
                    img.write_to(&mut buf, image::ImageFormat::Png)
                        .map_err(|e| format!("编码失败：{e}"))?;
                    let lines = engine.recognize(&buf.into_inner())?;
                    if !out.is_empty() {
                        out.push_str("\n\n");
                    }
                    out.push_str(&format!("=== {label} ===\n"));
                    let body = crate::ocr::format_result(&lines, smart);
                    if body.is_empty() {
                        out.push_str("（未识别到文字）\n");
                    } else {
                        out.push_str(&body);
                        out.push('\n');
                    }
                    count += 1;
                }
            }
            Ok((out, count, cancelled))
        }));
        let _ = toast;
        let _ = ctx;
    }

    /// 后台下载并安装 OCR 引擎（约 40 MB）。
    fn start_engine_install(&mut self, ctx: &egui::Context) {
        if self.ocr_engine_loading {
            return;
        }
        self.ocr_engine_loading = true;
        self.ocr_note = "正在下载 OCR 引擎（约 40 MB）…".to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::ocr::install_engine());
        });
        self.ocr_engine_rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }

    // ---------- PDF 工具 ----------

    fn ui_pdf(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        let busy = self.pdf_job.is_some();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "PDF 文件");
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "添加 PDF…").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("PDF", &["pdf"])
                            .pick_files()
                        {
                            self.pdf_files = files;
                        }
                    }
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.pdf_files.clear();
                    }
                });
                super::hint(ui, p, &format!("已选择 {} 个文件", self.pdf_files.len()));
                super::form_row(ui, p, "页码范围", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.pdf_pages).desired_width(90.0));
                });
                super::hint(ui, p, "如 1-3,5；留空为全部");
                super::form_row(ui, p, "拆分输出", |ui| {
                    egui::ComboBox::from_id_salt("doc-split-mode")
                        .width(150.0)
                        .selected_text(
                            ["合并为一个 PDF", "每页单独 PDF", "每 N 页一个 PDF"]
                                [self.pdf_split_mode.min(2)],
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.pdf_split_mode, 0, "合并为一个 PDF（提取选中页）");
                            ui.selectable_value(&mut self.pdf_split_mode, 1, "每页单独 PDF");
                            ui.selectable_value(&mut self.pdf_split_mode, 2, "每 N 页一个 PDF");
                        });
                });
                if self.pdf_split_mode == 2 {
                    super::form_row(ui, p, "每份页数", |ui| {
                        ui.add(egui::DragValue::new(&mut self.pdf_split_every).range(1..=999));
                    });
                }
                super::divider(ui, p);
                if super::primary_button_enabled(ui, p, self.pdf_files.len() >= 2 && !busy, "合并 PDF")
                    .clicked()
                {
                    self.run_pdf_merge(toast, ctx);
                }
                ui.horizontal(|ui| {
                    if super::icon_button_enabled(
                        ui,
                        p,
                        self.pdf_files.len() == 1 && !busy,
                        "拆分 PDF",
                    )
                    .clicked()
                    {
                        self.run_pdf_split(toast, ctx);
                    }
                    if super::icon_button_enabled(
                        ui,
                        p,
                        self.pdf_files.len() == 1 && !busy,
                        "旋转 90°",
                    )
                    .clicked()
                    {
                        self.run_pdf_rotate(90, toast, ctx);
                    }
                    if super::icon_button_enabled(
                        ui,
                        p,
                        self.pdf_files.len() == 1 && !busy,
                        "旋转 -90°",
                    )
                    .clicked()
                    {
                        self.run_pdf_rotate(-90, toast, ctx);
                    }
                });
                super::form_row(ui, p, "压缩质量", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.pdf_quality)
                            .range(30..=95)
                            .suffix(" %"),
                    );
                    if super::icon_button_enabled(
                        ui,
                        p,
                        self.pdf_files.len() == 1 && !busy,
                        "压缩 PDF",
                    )
                    .clicked()
                    {
                        self.run_pdf_compress(toast, ctx);
                    }
                });
                super::hint(ui, p, "重采样内嵌图片，文字与矢量内容不变");
                if busy {
                    super::busy_row(ui, p, "正在处理 PDF…");
                }
                if !self.pdf_note.is_empty() {
                    super::hint(ui, p, &self.pdf_note);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "文件清单");
                if self.pdf_files.is_empty() {
                    super::empty_state(ui, p, "尚未添加 PDF", "在左侧选择 PDF 文件后开始处理");
                } else {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        super::table(
                            ui,
                            p,
                            &["序号", "文件路径"],
                            self.pdf_files.len(),
                            |ui, i| {
                                super::cell_dim(ui, p, format!("{:02}", i + 1));
                                super::cell(
                                    ui,
                                    p,
                                    super::elide(&self.pdf_files[i].display().to_string(), 60),
                                );
                            },
                        );
                    });
                }
                ui.add_space(10.0);
                super::card(ui, p, |ui| {
                    ui.label(
                        egui::RichText::new("处理说明")
                            .size(fs::LABEL)
                            .strong()
                            .color(p.text),
                    );
                    super::hint(
                        ui,
                        p,
                        "合并与拆分直接搬运 PDF 页面对象，不重新压缩，文字与矢量内容保持原样。",
                    );
                    super::hint(
                        ui,
                        p,
                        "拆分可选择合并为一个 PDF、每页单独 PDF 或每 N 页一个 PDF；压缩只重采样内嵌图片；旋转按 90° 逐页写入页面角度。",
                    );
                });
            });
        });
    }

    fn run_pdf_merge(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let files = self.pdf_files.clone();
        let Some(target) = rfd::FileDialog::new()
            .set_file_name("合并结果.pdf")
            .save_file()
        else {
            return;
        };
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("合并 PDF", now, move || {
            let bytes = crate::pdf::merge_pdfs(&files)?;
            std::fs::write(&target, bytes).map_err(|e| format!("写入失败：{e}"))?;
            Ok(format!("已合并为 {}", target.display()))
        }));
        let _ = toast;
        let _ = ctx;
    }

    fn run_pdf_split(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let expr = self.pdf_pages.clone();
        let mode = self.pdf_split_mode.min(2);
        let every = self.pdf_split_every.max(1) as usize;
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("拆分 PDF", now, move || {
            let doc = lopdf::Document::load(&src).map_err(|e| format!("读取失败：{e}"))?;
            let total = doc.get_pages().len() as u32;
            let pages = if expr.trim().is_empty() {
                (1..=total).collect::<Vec<u32>>()
            } else {
                crate::pdf::parse_ranges(&expr, total)
            };
            if pages.is_empty() {
                return Err("页码范围无效".to_owned());
            }
            let stem = src
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "output".to_owned());
            match mode {
                0 => {
                    let bytes = crate::pdf::extract_pages(&src, &pages)?;
                    let path = dir.join(format!("{stem}-提取.pdf"));
                    std::fs::write(&path, bytes).map_err(|e| format!("写入失败：{e}"))?;
                    Ok(format!("已提取 {} 页到 {}", pages.len(), path.display()))
                }
                1 => {
                    for page in &pages {
                        let bytes = crate::pdf::extract_pages(&src, &[*page])?;
                        let path = dir.join(format!("{stem}_第{}页.pdf", page));
                        std::fs::write(&path, bytes).map_err(|e| format!("写入失败：{e}"))?;
                    }
                    Ok(format!("已拆分出 {} 个 PDF", pages.len()))
                }
                _ => {
                    let mut chunks = 0usize;
                    for chunk in pages.chunks(every) {
                        let bytes = crate::pdf::extract_pages(&src, chunk)?;
                        let (a, b) = (chunk[0], *chunk.last().unwrap_or(&chunk[0]));
                        let name = if a == b {
                            format!("{stem}_第{a}页.pdf")
                        } else {
                            format!("{stem}_第{a}-{b}页.pdf")
                        };
                        std::fs::write(dir.join(name), bytes)
                            .map_err(|e| format!("写入失败：{e}"))?;
                        chunks += 1;
                    }
                    Ok(format!("已按每 {every} 页拆分为 {chunks} 个 PDF"))
                }
            }
        }));
        let _ = toast;
        let _ = ctx;
    }

    fn run_pdf_compress(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let Some(target) = rfd::FileDialog::new()
            .set_file_name(format!(
                "{}_压缩.pdf",
                src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
            ))
            .save_file()
        else {
            return;
        };
        let quality = self.pdf_quality;
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("压缩 PDF", now, move || {
            let before = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            let (bytes, images) = crate::pdf::compress_pdf(&src, quality, 1600)?;
            std::fs::write(&target, &bytes).map_err(|e| format!("写入失败：{e}"))?;
            let after = bytes.len() as u64;
            let pct = if before > 0 {
                (after as f64 / before as f64 * 100.0).round() as i64
            } else {
                0
            };
            Ok(format!(
                "已压缩 {images} 张图片：{} → {}（{}%）· {}",
                human_size(before),
                human_size(after),
                pct,
                target.display()
            ))
        }));
        let _ = toast;
        let _ = ctx;
    }

    fn run_pdf_rotate(&mut self, degrees: i64, toast: &mut Toast, ctx: &egui::Context) {        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let Some(target) = rfd::FileDialog::new()
            .set_file_name(format!(
                "{}_旋转{degrees}度.pdf",
                src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
            ))
            .save_file()
        else {
            return;
        };
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("旋转 PDF", now, move || {
            let bytes = crate::pdf::rotate_pages(&src, degrees)?;
            std::fs::write(&target, bytes).map_err(|e| format!("写入失败：{e}"))?;
            Ok(format!("已保存 {}", target.display()))
        }));
        let _ = toast;
        let _ = ctx;
    }

    // ---------- 文档转换 ----------

    fn ui_convert(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        let busy = self.conv_job.is_some();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "转换设置");
                super::form_row(ui, p, "转换方式", |ui| {
                    for (i, name) in ["图片 → PDF", "PDF → 图片", "Word → PDF"].iter().enumerate() {
                        if ui.selectable_value(&mut self.conv_mode, i, *name).clicked() {
                            self.conv_files.clear();
                            self.conv_file_note.clear();
                        }
                    }
                });
                super::toolbar(ui, |ui| {
                    let pick_label = match self.conv_mode {
                        0 => "选择图片…",
                        1 => "选择 PDF…",
                        _ => "选择 Word 文档…",
                    };
                    if super::icon_button(ui, p, pick_label).clicked() {
                        let dialog = rfd::FileDialog::new();
                        let files = match self.conv_mode {
                            0 => dialog
                                .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                                .pick_files(),
                            1 => dialog.add_filter("PDF", &["pdf"]).pick_files(),
                            _ => dialog.add_filter("Word", &["docx", "doc"]).pick_files(),
                        };
                        if let Some(files) = files {
                            self.conv_files = files;
                        }
                    }
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.conv_files.clear();
                        self.conv_file_note.clear();
                    }
                });
                super::hint(ui, p, &format!("已选择 {} 个文件", self.conv_files.len()));
                if self.conv_mode != 2 {
                    super::form_row(ui, p, "分辨率", |ui| {
                        egui::ComboBox::from_id_salt("doc-conv-dpi")
                            .width(120.0)
                            .selected_text(format!("{} DPI", self.conv_dpi))
                            .show_ui(ui, |ui| {
                                for dpi in [96u32, 150, 200, 300, 600] {
                                    ui.selectable_value(
                                        &mut self.conv_dpi,
                                        dpi,
                                        format!("{dpi} DPI"),
                                    );
                                }
                            });
                    });
                }
                if self.conv_mode == 0 {
                    super::form_row(ui, p, "输出方式", |ui| {
                        egui::ComboBox::from_id_salt("doc-conv-img-output")
                            .width(140.0)
                            .selected_text(
                                ["合并为一个 PDF", "每张图片单独 PDF"][self.conv_img_output.min(1)],
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.conv_img_output, 0, "合并为一个 PDF");
                                ui.selectable_value(&mut self.conv_img_output, 1, "每张图片单独 PDF");
                            });
                    });
                    ui.checkbox(&mut self.conv_a4, "A4 适印（自动横竖，居中留白）");
                }
                if self.conv_mode == 1 {
                    super::form_row(ui, p, "导出格式", |ui| {
                        for (i, name) in ["PNG", "JPG"].iter().enumerate() {
                            ui.selectable_value(&mut self.conv_img_fmt, i, *name);
                        }
                    });
                    if self.conv_img_fmt == 1 {
                        super::slider_row(ui, p, "JPG 质量", |ui| {
                            ui.add(egui::Slider::new(&mut self.conv_jpg_quality, 60..=100));
                        });
                    }
                }
                if self.conv_mode == 1 {
                    super::form_row(ui, p, "页码范围", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.conv_pages).desired_width(90.0),
                        );
                    });
                    super::hint(ui, p, "如 1-3,5；留空为全部");
                }
                let need_dir = self.conv_mode != 0 || self.conv_img_output == 1;
                if need_dir {
                    super::form_row(ui, p, "输出到", |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.conv_out_dir)
                                .desired_width(110.0),
                        );
                        if super::icon_button(ui, p, "浏览…").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.conv_out_dir = dir.display().to_string();
                            }
                        }
                    });
                }
                super::divider(ui, p);
                match self.conv_mode {
                    0 => {
                        let single = self.conv_img_output == 1;
                        let can = !self.conv_files.is_empty()
                            && !busy
                            && (!single || !self.conv_out_dir.is_empty());
                        let label = if single { "开始逐张生成 PDF" } else { "图片合成为 PDF" };
                        if super::primary_button_enabled(ui, p, can, label).clicked() {
                            let files = self.conv_files.clone();
                            let dpi = self.conv_dpi as f32;
                            let a4 = self.conv_a4;
                            let paper = if a4 {
                                crate::pdf::PdfPaper::A4
                            } else {
                                crate::pdf::PdfPaper::Image
                            };
                            if !single {
                                let Some(target) = rfd::FileDialog::new()
                                    .set_file_name("图片合集.pdf")
                                    .save_file()
                                else {
                                    return;
                                };
                                let mut images = Vec::new();
                                for path in files {
                                    match encode::load(&path) {
                                        Ok(img) => images.push(img),
                                        Err(e) => {
                                            toast.show(ctx, ToastKind::Err, e);
                                            return;
                                        }
                                    }
                                }
                                match crate::pdf::images_to_pdf_with(&images, dpi, paper, 92) {
                                    Ok(bytes) => match std::fs::write(&target, bytes) {
                                        Ok(()) => {
                                            self.conv_note =
                                                format!("已生成 {}", target.display());
                                            toast.show(ctx, ToastKind::Ok, "PDF 已生成");
                                        }
                                        Err(e) => {
                                            toast.show(ctx, ToastKind::Err, e.to_string())
                                        }
                                    },
                                    Err(e) => toast.show(ctx, ToastKind::Err, e),
                                }
                            } else {
                                let out_dir = PathBuf::from(self.conv_out_dir.clone());
                                let now = now_secs();
                                self.conv_job = Some(Job::spawn("图片转 PDF", now, move || {
                                    let mut done = 0usize;
                                    let mut failed: Vec<String> = Vec::new();
                                    for path in &files {
                                        let stem = path
                                            .file_stem()
                                            .map(|s| s.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "image".to_owned());
                                        match encode::load(path).and_then(|img| {
                                            crate::pdf::images_to_pdf_with(&[img], dpi, paper, 92)
                                        }) {
                                            Ok(bytes) => {
                                                let target = out_dir.join(format!("{stem}.pdf"));
                                                match std::fs::write(&target, bytes) {
                                                    Ok(()) => done += 1,
                                                    Err(e) => failed.push(format!(
                                                        "{stem}：{e}"
                                                    )),
                                                }
                                            }
                                            Err(e) => failed.push(format!("{stem}：{e}")),
                                        }
                                    }
                                    if done == 0 && !failed.is_empty() {
                                        return Err(failed.join("；"));
                                    }
                                    Ok(if failed.is_empty() {
                                        format!("已生成 {done} 个 PDF 到 {}", out_dir.display())
                                    } else {
                                        format!(
                                            "已生成 {done} 个，{} 个失败：{}",
                                            failed.len(),
                                            failed.join("；")
                                        )
                                    })
                                }));
                            }
                        }
                        super::hint(
                            ui,
                            p,
                            if self.conv_img_output == 1 {
                                "每张图片按所选分辨率生成独立 PDF，写入输出文件夹。"
                            } else {
                                "按所选分辨率把图片逐页写入一个 PDF；适合扫描件、照片归档。"
                            },
                        );
                    }
                    1 => {
                        if super::primary_button_enabled(
                            ui,
                            p,
                            !self.conv_files.is_empty()
                                && !self.conv_out_dir.is_empty()
                                && !busy,
                            "开始转成图片",
                        )
                        .clicked()
                        {
                            self.run_pdf_to_images(toast, ctx);
                        }
                        super::hint(
                            ui,
                            p,
                            "用系统自带的 PDF 渲染组件逐页导出 PNG / JPG（Windows 10/11 内置，离线可用）。",
                        );
                    }
                    _ => {
                        if super::primary_button_enabled(
                            ui,
                            p,
                            !self.conv_files.is_empty()
                                && !self.conv_out_dir.is_empty()
                                && !busy,
                            "开始转成 PDF",
                        )
                        .clicked()
                        {
                            self.run_word_to_pdf(toast, ctx);
                        }
                        super::hint(
                            ui,
                            p,
                            "调用本机 Microsoft Word / WPS 另存为 PDF，保留原排版；未安装时需先用 Word 另存。",
                        );
                    }
                }
                if busy {
                    super::busy_row(ui, p, "转换中…");
                }
                if !self.conv_file_note.is_empty() {
                    super::hint(ui, p, &self.conv_file_note);
                }
                if !self.conv_note.is_empty() {
                    super::hint(ui, p, &self.conv_note);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "文件清单");
                if self.conv_files.is_empty() {
                    super::empty_state(ui, p, "尚未选择文件", "在左侧选择要转换的文件");
                } else {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        super::table(
                            ui,
                            p,
                            &["序号", "文件路径"],
                            self.conv_files.len(),
                            |ui, i| {
                                super::cell_dim(ui, p, format!("{:02}", i + 1));
                                super::cell(
                                    ui,
                                    p,
                                    super::elide(&self.conv_files[i].display().to_string(), 60),
                                );
                            },
                        );
                    });
                }
                ui.add_space(10.0);
                super::card(ui, p, |ui| {
                    ui.label(
                        egui::RichText::new("转换说明")
                            .size(fs::LABEL)
                            .strong()
                            .color(p.text),
                    );
                    super::hint(
                        ui,
                        p,
                        "图片 → PDF 支持逐页合并、每张单独 PDF 与 A4 适印；PDF → 图片可导出 PNG 或 JPG 并限定页码范围。",
                    );
                    super::hint(
                        ui,
                        p,
                        "Word → PDF 依赖本机 Office/WPS，转换后原文档不会被改动。",
                    );
                });
            });
        });
    }

    /// PDF → 图片：逐页渲染为 PNG。
    fn run_pdf_to_images(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let _ = toast;
        let _ = ctx;
        let files = self.conv_files.clone();
        let dpi = self.conv_dpi;
        let out_dir = PathBuf::from(&self.conv_out_dir);
        let jpg = self.conv_img_fmt == 1;
        let quality = self.conv_jpg_quality;
        let pages = if self.conv_pages.trim().is_empty() {
            None
        } else {
            Some(self.conv_pages.clone())
        };
        let now = now_secs();
        self.conv_job = Some(Job::spawn("PDF 转图片", now, move || {
            let mut total = 0;
            for path in &files {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "page".to_owned());
                let images: Vec<(u32, image::RgbaImage)> = if let Some(expr) = &pages {
                    // 按真实页数解析页码范围，避免 1000 的假上限把越界页也算进去；
                    // 选中多段时只保留范围内的页（如 1,3 不会把第 2 页一起导出）
                    let total_pages = crate::pdf::page_count(path)?;
                    let list = crate::pdf::parse_ranges(expr, total_pages);
                    if list.is_empty() {
                        continue;
                    }
                    let min = *list.iter().min().unwrap_or(&1);
                    let max = *list.iter().max().unwrap_or(&min);
                    let rendered = crate::pdf_render::render_pdf(path, dpi, Some((min, max)))?;
                    rendered
                        .into_iter()
                        .enumerate()
                        .filter_map(|(i, img)| {
                            let page_no = min + i as u32;
                            list.contains(&page_no).then_some((page_no, img))
                        })
                        .collect()
                } else {
                    crate::pdf_render::render_pdf(path, dpi, None)?
                        .into_iter()
                        .enumerate()
                        .map(|(i, img)| (i as u32 + 1, img))
                        .collect()
                };
                for (page_no, img) in &images {
                    let (ext, fmt, q) = if jpg {
                        ("jpg", Format::Jpeg, quality)
                    } else {
                        ("png", Format::Png, 92)
                    };
                    let target = out_dir.join(format!("{stem}-{page_no}.{ext}"));
                    encode::save(&target, img, fmt, q, dpi, [255, 255, 255])?;
                    total += 1;
                }
            }
            Ok(format!("已导出 {total} 张图片到 {}", out_dir.display()))
        }));
    }

    /// Word → PDF：调用本机 Office/WPS。
    fn run_word_to_pdf(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let _ = toast;
        let _ = ctx;
        let files = self.conv_files.clone();
        let out_dir = PathBuf::from(&self.conv_out_dir);
        let now = now_secs();
        self.conv_job = Some(Job::spawn("Word 转 PDF", now, move || {
            let mut done = 0;
            let mut failed: Vec<String> = Vec::new();
            for path in &files {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "document".to_owned());
                let target = out_dir.join(format!("{stem}.pdf"));
                match crate::word::word_to_pdf(path, &target) {
                    Ok(()) => done += 1,
                    Err(e) => failed.push(format!(
                        "{}：{e}",
                        path.file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default()
                    )),
                }
            }
            if done == 0 {
                return Err(failed.join("；"));
            }
            if failed.is_empty() {
                Ok(format!("已转换 {done} 个文档到 {}", out_dir.display()))
            } else {
                Ok(format!(
                    "已转换 {done} 个，{} 个失败：{}",
                    failed.len(),
                    failed.join("；")
                ))
            }
        }));
    }

    // ---------- 文档水印 ----------

    fn ui_watermark(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "水印设置");
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "选择图片 / PDF…").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("图片 / PDF", &["pdf", "jpg", "jpeg", "png", "webp", "bmp"])
                            .pick_files()
                        {
                            self.wm_files = files;
                        }
                    }
                    if super::icon_button(ui, p, "清空").clicked() {
                        self.wm_files.clear();
                    }
                });
                let pdf_n = self
                    .wm_files
                    .iter()
                    .filter(|p| {
                        p.extension()
                            .map(|e| e.eq_ignore_ascii_case("pdf"))
                            .unwrap_or(false)
                    })
                    .count();
                super::hint(
                    ui,
                    p,
                    &if pdf_n > 0 {
                        format!("已选择 {} 个文件（含 PDF {pdf_n} 个）", self.wm_files.len())
                    } else {
                        format!("已选择 {} 个文件", self.wm_files.len())
                    },
                );
                super::form_row(ui, p, "水印类型", |ui| {
                    ui.selectable_value(&mut self.wm_mode, 0, "文字水印");
                    ui.selectable_value(&mut self.wm_mode, 1, "图片水印");
                });
                if self.wm_mode == 0 {
                    super::form_row(ui, p, "水印文字", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.wm_text).desired_width(140.0));
                    });
                    super::slider_row(ui, p, "字号", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.wm_size, 2..=30)
                                .suffix("% 短边")
                                .fixed_decimals(0),
                        );
                    });
                    super::form_row(ui, p, "颜色", |ui| {
                        let mut color = egui::Color32::from_rgb(
                            self.wm_color[0],
                            self.wm_color[1],
                            self.wm_color[2],
                        );
                        if ui.color_edit_button_srgba(&mut color).changed() {
                            self.wm_color = [color.r(), color.g(), color.b()];
                        }
                    });
                } else {
                    super::toolbar(ui, |ui| {
                        if super::icon_button(ui, p, "选择水印图片…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp"])
                                .pick_file()
                            {
                                self.wm_image = Some(path);
                            }
                        }
                    });
                    super::hint(
                        ui,
                        p,
                        &self
                            .wm_image
                            .as_ref()
                            .map(|p| {
                                p.file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| p.display().to_string())
                            })
                            .unwrap_or_else(|| "未选择水印图片（PNG 透明图效果最佳）".to_owned()),
                    );
                    super::slider_row(ui, p, "缩放", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.wm_scale_pct, 10..=60)
                                .suffix("% 短边")
                                .fixed_decimals(0),
                        );
                    });
                }
                super::slider_row(ui, p, "不透明度", |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.wm_opacity, 5..=100).suffix("%"),
                    );
                });
                super::slider_row(ui, p, "旋转角度", |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.wm_rotate, 0.0..=360.0)
                            .suffix("°")
                            .fixed_decimals(0),
                    );
                });
                super::form_row(ui, p, "位置", |ui| {
                    egui::ComboBox::from_id_salt("doc-wm-pos")
                        .width(110.0)
                        .selected_text(
                            [
                                "左上", "上中", "右上", "左中", "正中", "右中", "左下", "下中",
                                "右下", "平铺",
                            ][self.wm_pos.min(9)],
                        )
                        .show_ui(ui, |ui| {
                            for (i, name) in [
                                "左上", "上中", "右上", "左中", "正中", "右中", "左下", "下中",
                                "右下", "平铺",
                            ]
                            .iter()
                            .enumerate()
                            {
                                ui.selectable_value(&mut self.wm_pos, i, *name);
                            }
                        });
                });
                if self.wm_pos >= 9 {
                    super::form_row(ui, p, "平铺列数", |ui| {
                        ui.add(egui::DragValue::new(&mut self.wm_cols).range(1..=8));
                    });
                }
                super::divider(ui, p);
                let ready = !self.wm_files.is_empty()
                    && self.wm_job.is_none()
                    && if self.wm_mode == 0 {
                        !self.wm_text.trim().is_empty()
                    } else {
                        self.wm_image.is_some()
                    };
                if super::primary_button_enabled(ui, p, ready, "加水印并另存").clicked() {
                    let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                        return;
                    };
                    let files = self.wm_files.clone();
                    let opts = crate::watermark::WatermarkOpts {
                        mode: self.wm_mode,
                        text: self.wm_text.clone(),
                        size_pct: self.wm_size,
                        opacity: self.wm_opacity as f32 / 100.0,
                        color: self.wm_color,
                        pos: self.wm_pos,
                        rotate: self.wm_rotate,
                        cols: self.wm_cols,
                        scale_pct: self.wm_scale_pct,
                    };
                    let mark_path = self.wm_image.clone();
                    let now = now_secs();
                    self.wm_job = Some(Job::spawn("文档水印", now, move || {
                        let mark_img = if opts.mode == 1 {
                            let path = mark_path
                                .as_ref()
                                .ok_or_else(|| "请选择水印图片".to_owned())?;
                            Some(encode::load(path)?)
                        } else {
                            None
                        };
                        // 另存到所选目录的「加水印输出」子文件夹，不覆盖原文件
                        let out_dir = dir.join("加水印输出");
                        std::fs::create_dir_all(&out_dir)
                            .map_err(|e| format!("创建输出目录失败：{e}"))?;
                        let mut imgs = 0usize;
                        let mut pdfs = 0usize;
                        let mut pdf_pages = 0usize;
                        let mut skipped = 0usize;
                        for path in &files {
                            let ext = path
                                .extension()
                                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                                .unwrap_or_default();
                            let stem = path
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| "file".to_owned());
                            if ext == "pdf" {
                                let rendered = match crate::pdf_render::render_pdf(path, 150, None) {
                                    Ok(v) => v,
                                    Err(_) => {
                                        skipped += 1;
                                        continue;
                                    }
                                };
                                let mut pages = Vec::with_capacity(rendered.len());
                                let mut ok = true;
                                for img in &rendered {
                                    match crate::watermark::apply(img, &opts, mark_img.as_ref()) {
                                        Some(p) => pages.push(p),
                                        None => {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if !ok || pages.is_empty() {
                                    skipped += 1;
                                    continue;
                                }
                                match crate::pdf::images_to_pdf(&pages, 150.0) {
                                    Ok(bytes) => {
                                        let target = out_dir.join(format!("{stem}.pdf"));
                                        if std::fs::write(&target, bytes).is_ok() {
                                            pdf_pages += pages.len();
                                            pdfs += 1;
                                        } else {
                                            skipped += 1;
                                        }
                                    }
                                    Err(_) => skipped += 1,
                                }
                            } else {
                                let Ok(img) = encode::load(path) else {
                                    skipped += 1;
                                    continue;
                                };
                                let Some(out) =
                                    crate::watermark::apply(&img, &opts, mark_img.as_ref())
                                else {
                                    skipped += 1;
                                    continue;
                                };
                                let name = path
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| format!("{stem}.png"));
                                let target = out_dir.join(name);
                                let fmt = Format::from_ext(
                                    target
                                        .extension()
                                        .map(|e| e.to_string_lossy().to_string())
                                        .unwrap_or_default()
                                        .as_str(),
                                );
                                if encode::save(&target, &out, fmt, 92, 300, [255, 255, 255])
                                    .is_ok()
                                {
                                    imgs += 1;
                                } else {
                                    skipped += 1;
                                }
                            }
                        }
                        let mut parts: Vec<String> = Vec::new();
                        if imgs > 0 {
                            parts.push(format!("{imgs} 张图片"));
                        }
                        if pdfs > 0 {
                            parts.push(format!("{pdfs} 个 PDF（共 {pdf_pages} 页）"));
                        }
                        if parts.is_empty() {
                            return Err(format!(
                                "没有文件处理成功（跳过 {skipped} 个），请检查文件是否可读"
                            ));
                        }
                        let mut msg = format!(
                            "已处理 {}，保存到 {}",
                            parts.join(" + "),
                            out_dir.display()
                        );
                        if skipped > 0 {
                            msg.push_str(&format!("（跳过 {skipped} 个）"));
                        }
                        Ok(msg)
                    }));
                }
                if self.wm_job.is_some() {
                    super::busy_row(ui, p, "处理中…");
                }
                if !self.wm_note.is_empty() {
                    super::hint(ui, p, &self.wm_note);
                }
                let _ = toast;
                let _ = ctx;
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "水印预览");
                let mark_name = self
                    .wm_image
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                let key = format!(
                    "{}|{}|{}|{}|{:?}|{}|{:.1}|{}|{}|{}",
                    self.wm_mode,
                    self.wm_text,
                    self.wm_size,
                    self.wm_opacity,
                    self.wm_color,
                    self.wm_pos,
                    self.wm_rotate,
                    self.wm_cols,
                    self.wm_scale_pct,
                    mark_name
                );
                if key != self.wm_preview_key {
                    self.wm_preview_key = key;
                    let page = image::RgbaImage::from_pixel(
                        525,
                        744,
                        image::Rgba([255, 255, 255, 255]),
                    );
                    let opts = crate::watermark::WatermarkOpts {
                        mode: self.wm_mode,
                        text: self.wm_text.clone(),
                        size_pct: self.wm_size,
                        opacity: self.wm_opacity as f32 / 100.0,
                        color: self.wm_color,
                        pos: self.wm_pos,
                        rotate: self.wm_rotate,
                        cols: self.wm_cols,
                        scale_pct: self.wm_scale_pct,
                    };
                    let mark = if self.wm_mode == 1 {
                        self.wm_image.as_ref().and_then(|p| encode::load(p).ok())
                    } else {
                        None
                    };
                    if let Some(out) = crate::watermark::apply(&page, &opts, mark.as_ref()) {
                        let color = egui::ColorImage::from_rgba_unmultiplied(
                            [out.width() as usize, out.height() as usize],
                            out.as_raw(),
                        );
                        match &mut self.wm_preview_tex {
                            Some(tex) => tex.set(color, egui::TextureOptions::LINEAR),
                            None => {
                                self.wm_preview_tex = Some(ctx.load_texture(
                                    "wm-preview",
                                    color,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                    }
                }
                super::hint(ui, p, "A4 纸面预览 · 实际按原图 / PDF 页面尺寸等比绘制");
                ui.add_space(6.0);
                let avail = ui.available_size();
                if let Some(tex) = self.wm_preview_tex.clone() {
                    let aspect = 210.0_f32 / 297.0;
                    let mut h = (avail.y - 52.0).max(180.0);
                    let mut w = h * aspect;
                    if w > avail.x - 8.0 {
                        w = (avail.x - 8.0).max(120.0);
                        h = w / aspect;
                    }
                    let (rect, resp) = ui
                        .vertical_centered(|ui| {
                            ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click())
                        })
                        .inner;
                    ui.painter().image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(1.0_f32, p.border),
                        egui::StrokeKind::Inside,
                    );
                    if resp.clicked() && self.wm_pos < 9 {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let col = (((pos.x - rect.left()) / rect.width()) * 3.0)
                                .floor()
                                .clamp(0.0, 2.0) as usize;
                            let row = (((pos.y - rect.top()) / rect.height()) * 3.0)
                                .floor()
                                .clamp(0.0, 2.0) as usize;
                            self.wm_pos = row * 3 + col;
                        }
                    }
                }
                ui.add_space(8.0);
                let mode_desc = if self.wm_mode == 1 {
                    format!("图片水印 · 缩放 {}% 短边", self.wm_scale_pct)
                } else {
                    format!("文字水印 · 字号 {}% 短边", self.wm_size)
                };
                let pos_desc = if self.wm_pos >= 9 {
                    format!("平铺 {} 列", self.wm_cols)
                } else {
                    "九宫格定位（可点击纸面切换）".to_owned()
                };
                super::hint(
                    ui,
                    p,
                    &format!(
                        "{} 个待处理 · {} · {} · 输出到所选目录的「加水印输出」子文件夹",
                        self.wm_files.len(),
                        mode_desc,
                        pos_desc
                    ),
                );
                if self.wm_mode == 1 && self.wm_image.is_none() {
                    super::hint(ui, p, "请先选择水印图片");
                }
            });
        });
    }

    // ---------- PDF 阅读器 ----------

    fn ui_read_pdf(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        // 键盘翻页 / 缩放（未聚焦输入框时）
        if self.read_doc.is_some() && !ctx.wants_keyboard_input() {
            let (prev, next, first, last, zoom_in, zoom_out) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp),
                    i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::PageDown),
                    i.key_pressed(egui::Key::Home),
                    i.key_pressed(egui::Key::End),
                    i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
                    i.key_pressed(egui::Key::Minus),
                )
            });
            if prev && self.read_page > 0 {
                self.read_page -= 1;
            }
            if next && self.read_page + 1 < self.read_total {
                self.read_page += 1;
            }
            if first {
                self.read_page = 0;
            }
            if last && self.read_total > 0 {
                self.read_page = self.read_total - 1;
            }
            if zoom_in {
                self.read_zoom = (self.read_zoom + 0.1).min(3.0);
            }
            if zoom_out {
                self.read_zoom = (self.read_zoom - 0.1).max(0.5);
            }
        }
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "PDF 阅读器");
                if super::primary_button(ui, p, "打开 PDF…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PDF 文档", &["pdf"])
                        .pick_file()
                    {
                        match crate::pdf::page_count(&path) {
                            Ok(n) if n > 0 => {
                                self.read_doc = Some(path);
                                self.read_total = n as usize;
                                self.read_page = 0;
                                self.read_zoom = 1.0;
                                self.read_key = None;
                                self.read_pending = None;
                                self.read_rx = None;
                                self.read_tex = None;
                                self.read_note.clear();
                            }
                            Ok(_) => toast.show(ctx, ToastKind::Err, "该 PDF 没有页面"),
                            Err(e) => toast.show(ctx, ToastKind::Err, e),
                        }
                    }
                }
                if let Some(doc) = &self.read_doc {
                    let name = doc
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    super::hint(ui, p, &super::elide(&name, 30));
                    super::divider(ui, p);
                    super::form_row(ui, p, "页码", |ui| {
                        let mut page1 = self.read_page + 1;
                        if ui
                            .add(
                                egui::DragValue::new(&mut page1)
                                    .range(1..=self.read_total.max(1)),
                            )
                            .changed()
                        {
                            self.read_page =
                                (page1.saturating_sub(1)).min(self.read_total.saturating_sub(1));
                        }
                        ui.label(
                            egui::RichText::new(format!("/ {}", self.read_total))
                                .size(fs::SMALL)
                                .color(p.text_dim),
                        );
                    });
                    super::toolbar(ui, |ui| {
                        if super::icon_button_enabled(ui, p, self.read_page > 0, "上一页").clicked()
                        {
                            self.read_page -= 1;
                        }
                        if super::icon_button_enabled(
                            ui,
                            p,
                            self.read_page + 1 < self.read_total,
                            "下一页",
                        )
                        .clicked()
                        {
                            self.read_page += 1;
                        }
                    });
                    super::divider(ui, p);
                    super::form_row(ui, p, "缩放", |ui| {
                        if super::icon_button(ui, p, "缩小").clicked() {
                            self.read_zoom = (self.read_zoom - 0.1).max(0.5);
                        }
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.read_zoom * 100.0))
                                .size(fs::SMALL)
                                .color(p.text),
                        );
                        if super::icon_button(ui, p, "放大").clicked() {
                            self.read_zoom = (self.read_zoom + 0.1).min(3.0);
                        }
                    });
                    if super::icon_button(ui, p, "实际大小（100%）").clicked() {
                        self.read_zoom = 1.0;
                    }
                    super::hint(
                        ui,
                        p,
                        "← / → 或 PageUp / PageDown 翻页 · Home / End 首末页 · Ctrl + 滚轮缩放",
                    );
                } else {
                    super::hint(ui, p, "选择 PDF 文件后可逐页阅读、缩放与跳页");
                }
                if !self.read_note.is_empty() {
                    super::hint(ui, p, &self.read_note);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                if self.read_doc.is_none() {
                    super::empty_state(ui, p, "尚未打开 PDF", "点击左侧「打开 PDF…」选择文档");
                    return;
                }
                // Ctrl + 滚轮缩放
                let scroll = ui.input(|i| {
                    if i.modifiers.ctrl {
                        i.raw_scroll_delta.y
                    } else {
                        0.0
                    }
                });
                if scroll.abs() > 0.1 {
                    let delta = if scroll > 0.0 { 0.1 } else { -0.1 };
                    self.read_zoom = (self.read_zoom + delta).clamp(0.5, 3.0);
                }
                self.ensure_read_render(ctx);
                super::section_title(ui, p, "页面预览");
                super::hint(
                    ui,
                    p,
                    &format!(
                        "第 {} / {} 页 · {:.0}%",
                        self.read_page + 1,
                        self.read_total.max(1),
                        self.read_zoom * 100.0
                    ),
                );
                ui.add_space(6.0);
                let avail_h = (ui.available_height() - 6.0).max(160.0);
                egui::Frame::new()
                    .fill(p.canvas)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        egui::ScrollArea::both()
                            .max_height(avail_h - 20.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(tex) = &self.read_tex {
                                    let size = tex.size_vec2() * 0.8;
                                    ui.vertical_centered(|ui| {
                                        let (rect, _) = ui
                                            .allocate_exact_size(size, egui::Sense::hover());
                                        ui.painter().image(
                                            tex.id(),
                                            rect,
                                            egui::Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            egui::Color32::WHITE,
                                        );
                                    });
                                } else {
                                    super::busy_row(ui, p, "正在渲染页面…");
                                }
                            });
                    });
            });
        });
    }

    /// 当前页/缩放变化时在后台重新渲染（一次只保留一个在途请求）。
    fn ensure_read_render(&mut self, ctx: &egui::Context) {
        let Some(path) = self.read_doc.clone() else {
            return;
        };
        let zkey = (self.read_zoom * 100.0).round() as u32;
        let key = (self.read_page, zkey);
        if self.read_key == Some(key) || self.read_pending.is_some() {
            return;
        }
        self.read_pending = Some(key);
        self.read_tex = None;
        let dpi = ((120.0 * self.read_zoom).round() as u32).clamp(72, 600);
        let page = self.read_page as u32 + 1;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::pdf_render::render_pdf(&path, dpi, Some((page, page)))
                .and_then(|v| v.into_iter().next().ok_or_else(|| "没有渲染出页面".to_owned()));
            let _ = tx.send((key, result));
        });
        self.read_rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    // ---------- 阅读与打印 ----------

    // ---------- 窗口拖放 ----------

    /// 接收窗口拖放，按当前子页签分派到对应文件列表，返回提示文案。
    pub fn handle_dropped(&mut self, paths: &[PathBuf], _ctx: &egui::Context) -> Option<String> {
        if paths.is_empty() {
            return None;
        }
        let has_ext = |p: &PathBuf, list: &[&str]| -> bool {
            p.is_file()
                && p.extension()
                    .map(|e| list.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
                    .unwrap_or(false)
        };
        let img_or_pdf = ["jpg", "jpeg", "png", "webp", "bmp", "pdf"];
        let imgs = ["jpg", "jpeg", "png", "webp", "bmp"];
        let mut added = 0usize;
        match self.tab {
            0 => {
                for p in paths {
                    if has_ext(p, &img_or_pdf) && !self.ocr_files.contains(p) {
                        self.ocr_files.push(p.clone());
                        added += 1;
                    }
                }
                (added > 0).then(|| format!("已加入 {added} 个识别文件"))
            }
            1 => {
                for p in paths {
                    if has_ext(p, &["pdf"]) && !self.pdf_files.contains(p) {
                        self.pdf_files.push(p.clone());
                        added += 1;
                    }
                }
                (added > 0).then(|| format!("已加入 {added} 个 PDF"))
            }
            2 => {
                let list: &[&str] = match self.conv_mode {
                    0 => &imgs,
                    1 => &["pdf"],
                    _ => &["docx", "doc"],
                };
                for p in paths {
                    if has_ext(p, list) && !self.conv_files.contains(p) {
                        self.conv_files.push(p.clone());
                        added += 1;
                    }
                }
                (added > 0).then(|| format!("已加入 {added} 个待转换文件"))
            }
            3 => {
                for p in paths {
                    if has_ext(p, &img_or_pdf) && !self.wm_files.contains(p) {
                        self.wm_files.push(p.clone());
                        added += 1;
                    }
                }
                (added > 0).then(|| format!("已加入 {added} 个水印文件"))
            }
            4 => {
                let Some(path) = paths.iter().find(|p| has_ext(p, &["pdf"])) else {
                    return Some("请拖入一个 PDF 文件".to_owned());
                };
                match crate::pdf::page_count(path) {
                    Ok(n) if n > 0 => {
                        self.read_doc = Some(path.clone());
                        self.read_total = n as usize;
                        self.read_page = 0;
                        self.read_zoom = 1.0;
                        self.read_key = None;
                        self.read_pending = None;
                        self.read_rx = None;
                        self.read_tex = None;
                        self.read_note.clear();
                        Some(format!(
                            "已打开 {}（{n} 页）",
                            path.file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default()
                        ))
                    }
                    Ok(_) => Some("该 PDF 没有页面".to_owned()),
                    Err(e) => Some(e),
                }
            }
            _ => {
                let docs = ["pdf", "txt", "docx", "doc"];
                let mut fresh: Vec<PathBuf> = Vec::new();
                for p in paths {
                    if has_ext(p, &docs) && !self.print_files.contains(p) {
                        fresh.push(p.clone());
                        added += 1;
                    }
                }
                if !fresh.is_empty() {
                    self.append_print_files(fresh);
                }
                (added > 0).then(|| format!("已加入 {added} 个文档到打印队列"))
            }
        }
    }

    /// 追加文档到打印队列（默认勾选，预取 PDF 页数）。
    fn append_print_files(&mut self, files: Vec<PathBuf>) {
        for p in files {
            let pages = if p
                .extension()
                .map(|e| e.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false)
            {
                crate::pdf::page_count(&p).ok()
            } else {
                None
            };
            self.print_files.push(p);
            self.print_checked.push(true);
            self.print_pages.push(pages);
        }
    }

    /// 设置打印队列并预取 PDF 页数（其他类型显示「—」）。
    fn set_print_files(&mut self, files: Vec<PathBuf>) {
        self.print_pages = files
            .iter()
            .map(|p| {
                let is_pdf = p
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(false);
                if is_pdf {
                    crate::pdf::page_count(p).ok()
                } else {
                    None
                }
            })
            .collect();
        self.print_checked = vec![true; files.len()];
        self.print_files = files;
    }

    fn ui_reader(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        if self.reader_printers.is_empty() {
            self.reader_printers = crate::printing::printers();
            if self.reader_printer.is_empty() {
                self.reader_printer = crate::printing::default_printer();
            }
        }
        let checked_count = self.print_checked.iter().filter(|c| **c).count();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "文档打印");
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "选择文档…").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("文档", &["pdf", "txt", "docx", "doc"])
                            .pick_files()
                        {
                            self.set_print_files(files);
                        }
                    }
                    if super::icon_button_enabled(ui, p, !self.print_files.is_empty(), "清空")
                        .clicked()
                    {
                        self.print_files.clear();
                        self.print_checked.clear();
                        self.print_pages.clear();
                    }
                });
                super::hint(
                    ui,
                    p,
                    &format!(
                        "已选择 {} 个文档 · 已勾选 {} 个",
                        self.print_files.len(),
                        checked_count
                    ),
                );
                super::divider(ui, p);
                let checked_files: Vec<PathBuf> = self
                    .print_files
                    .iter()
                    .zip(self.print_checked.iter())
                    .filter(|(_, c)| **c)
                    .map(|(p, _)| p.clone())
                    .collect();
                if super::primary_button_enabled(
                    ui,
                    p,
                    !checked_files.is_empty(),
                    "用系统阅读器打开",
                )
                .clicked()
                {
                    for path in &checked_files {
                        open_with_default(path);
                    }
                    toast.show(ctx, ToastKind::Ok, "已交给系统默认程序打开");
                }
                if super::icon_button_enabled(
                    ui,
                    p,
                    !checked_files.is_empty()
                        && !self.reader_printer.is_empty()
                        && self.pdf_job.is_none(),
                    "打印选中的 PDF（所选打印机）",
                )
                .clicked()
                {
                    self.run_direct_print_filtered(toast, ctx, true);
                }
                super::divider(ui, p);
                super::form_row(ui, p, "打印模式", |ui| {
                    egui::ComboBox::from_id_salt("doc-print-mode")
                        .width(150.0)
                        .selected_text(
                            ["列队顺序打印", "合并打印（一个任务）"][self.print_mode.min(1)],
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.print_mode, 0, "列队顺序打印（每文件独立任务）");
                            ui.selectable_value(&mut self.print_mode, 1, "合并打印（PDF/TXT 合并为一个任务）");
                        });
                });
                super::form_row(ui, p, "打印机", |ui| {
                    egui::ComboBox::from_id_salt("doc-printer")
                        .width(140.0)
                        .selected_text(if self.reader_printer.is_empty() {
                            "未检测到打印机".to_owned()
                        } else {
                            self.reader_printer.clone()
                        })
                        .show_ui(ui, |ui| {
                            for name in &self.reader_printers {
                                ui.selectable_value(&mut self.reader_printer, name.clone(), name);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    if super::icon_button(ui, p, "刷新打印机").clicked() {
                        self.reader_printers = crate::printing::printers();
                        self.reader_printer = crate::printing::default_printer();
                    }
                });
                super::form_row(ui, p, "份数", |ui| {
                    ui.add(egui::DragValue::new(&mut self.reader_copies).range(1..=99));
                });
                super::form_row(ui, p, "单双面", |ui| {
                    for (i, name) in crate::printing::Duplex::labels().iter().enumerate() {
                        ui.selectable_value(&mut self.reader_duplex, i, *name);
                    }
                });
                super::divider(ui, p);
                let can = !checked_files.is_empty()
                    && !self.reader_printer.is_empty()
                    && self.pdf_job.is_none();
                if super::primary_button_enabled(ui, p, can, "直接打印（静默）").clicked() {
                    self.run_direct_print(toast, ctx);
                }
                if self.pdf_job.is_some() {
                    super::busy_row(ui, p, "正在渲染并打印…");
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "打印队列");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::chip(
                            ui,
                            p,
                            &format!("已勾选 {} / {}", checked_count, self.print_files.len()),
                            if checked_count > 0 { p.green } else { p.text_dim },
                        );
                    });
                });
                if self.print_files.is_empty() {
                    super::empty_state(ui, p, "队列为空", "支持 PDF / TXT / DOCX / DOC");
                } else {
                    super::toolbar(ui, |ui| {
                        if super::icon_button(ui, p, "全选").clicked() {
                            for c in &mut self.print_checked {
                                *c = true;
                            }
                        }
                        if super::icon_button(ui, p, "取消全选").clicked() {
                            for c in &mut self.print_checked {
                                *c = false;
                            }
                        }
                    });
                    enum QAction {
                        Toggle(usize, bool),
                        Up(usize),
                        Down(usize),
                        Remove(usize),
                    }
                    let mut action: Option<QAction> = None;
                    let snapshot: Vec<(PathBuf, bool, Option<u32>)> = self
                        .print_files
                        .iter()
                        .enumerate()
                        .map(|(i, f)| {
                            (
                                f.clone(),
                                self.print_checked.get(i).copied().unwrap_or(true),
                                self.print_pages.get(i).copied().flatten(),
                            )
                        })
                        .collect();
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        super::table(
                            ui,
                            p,
                            &["", "序号", "文件名", "类型", "页数", "操作"],
                            snapshot.len(),
                            |ui, i| {
                                let (path, checked, pages) = &snapshot[i];
                                let mut chk = *checked;
                                if ui.checkbox(&mut chk, "").changed() {
                                    action = Some(QAction::Toggle(i, chk));
                                }
                                super::cell_dim(ui, p, format!("{:02}", i + 1));
                                let name = path
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.display().to_string());
                                super::cell(ui, p, super::elide(&name, 30));
                                let ext = path
                                    .extension()
                                    .map(|e| e.to_string_lossy().to_ascii_uppercase())
                                    .unwrap_or_default();
                                super::cell_dim(ui, p, ext);
                                let page_text = match pages {
                                    Some(n) => format!("{n} 页"),
                                    None => {
                                        let is_pdf = path
                                            .extension()
                                            .map(|e| e.eq_ignore_ascii_case("pdf"))
                                            .unwrap_or(false);
                                        if is_pdf { "—".to_owned() } else { "—".to_owned() }
                                    }
                                };
                                super::cell_dim(ui, p, page_text);
                                ui.horizontal(|ui| {
                                    if super::icon_button_enabled(ui, p, i > 0, "上移").clicked() {
                                        action = Some(QAction::Up(i));
                                    }
                                    if super::icon_button_enabled(
                                        ui,
                                        p,
                                        i + 1 < snapshot.len(),
                                        "下移",
                                    )
                                    .clicked()
                                    {
                                        action = Some(QAction::Down(i));
                                    }
                                    if super::icon_button(ui, p, "移除").clicked() {
                                        action = Some(QAction::Remove(i));
                                    }
                                });
                            },
                        );
                    });
                    if let Some(act) = action {
                        match act {
                            QAction::Toggle(i, v) => {
                                if let Some(c) = self.print_checked.get_mut(i) {
                                    *c = v;
                                }
                            }
                            QAction::Up(i) if i > 0 => {
                                self.print_files.swap(i, i - 1);
                                self.print_checked.swap(i, i - 1);
                                self.print_pages.swap(i, i - 1);
                            }
                            QAction::Down(i) if i + 1 < self.print_files.len() => {
                                self.print_files.swap(i, i + 1);
                                self.print_checked.swap(i, i + 1);
                                self.print_pages.swap(i, i + 1);
                            }
                            QAction::Remove(i) => {
                                self.print_files.remove(i);
                                self.print_checked.remove(i);
                                self.print_pages.remove(i);
                            }
                            _ => {}
                        }
                    }
                }
                ui.add_space(10.0);
                super::card(ui, p, |ui| {
                    ui.label(
                        egui::RichText::new("打印方式")
                            .size(fs::LABEL)
                            .strong()
                            .color(p.text),
                    );
                    super::hint(
                        ui,
                        p,
                        "「列队顺序打印」：按队列顺序为每个文档各自提交一个打印任务；「合并打印」：勾选的 PDF/TXT 页面合并为一个打印任务，DOCX 仍交 Word 单独打印。",
                    );
                    super::hint(
                        ui,
                        p,
                        "PDF 与 TXT 在本应用内渲染成 300DPI 位图后静默打印，支持份数与单双面；DOCX/DOC 交给本机 Word/WPS 打印。",
                    );
                });
            });
        });
    }

    /// 文档直接打印：PDF 渲染位图、TXT 排版位图后走 GDI；DOCX 交给 Word/WPS。
    ///
    /// 仅处理队列中已勾选的文档：
    /// - 列队模式：每个文档独立提交打印任务；
    /// - 合并模式：勾选的 PDF/TXT 页面合并成一个打印任务（同一 StartDoc），
    ///   DOCX/DOC 仍交给 Word/WPS 单独打印。
    fn run_direct_print(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        self.run_direct_print_filtered(toast, ctx, false);
    }

    /// 打印队列中已勾选的文档；`only_pdf` 为 true 时只处理 PDF 文件。
    fn run_direct_print_filtered(
        &mut self,
        toast: &mut Toast,
        ctx: &egui::Context,
        only_pdf: bool,
    ) {
        let selected: Vec<PathBuf> = self
            .print_files
            .iter()
            .zip(self.print_checked.iter())
            .filter(|(_, c)| **c)
            .map(|(p, _)| p.clone())
            .filter(|p| {
                !only_pdf
                    || p.extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf"))
                        .unwrap_or(false)
            })
            .collect();
        if selected.is_empty() {
            toast.show(
                ctx,
                ToastKind::Info,
                if only_pdf {
                    "请先勾选要打印的 PDF"
                } else {
                    "请先勾选要打印的文档"
                },
            );
            return;
        }
        let printer = self.reader_printer.clone();
        if printer.is_empty() {
            toast.show(ctx, ToastKind::Info, "没有可用打印机");
            return;
        }
        let copies = self.reader_copies;
        let duplex = crate::printing::Duplex::from_index(self.reader_duplex);
        let merge = self.print_mode == 1;
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("直接打印文档", now, move || {
            let mut pages = 0usize;
            let mut docs = 0usize;
            if merge {
                let mut merged: Vec<image::RgbaImage> = Vec::new();
                let mut words: Vec<PathBuf> = Vec::new();
                for path in &selected {
                    let ext = path
                        .extension()
                        .map(|e| e.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    match ext.as_str() {
                        "pdf" => {
                            merged.extend(crate::pdf_render::render_pdf(path, 300, None)?);
                        }
                        "txt" => {
                            let text = crate::text_print::read_text_file(path)?;
                            merged.extend(crate::text_print::layout_text_pages(&text));
                        }
                        _ => words.push(path.clone()),
                    }
                }
                if !merged.is_empty() {
                    pages = merged.len();
                    crate::printing::print_images(&merged, &printer, copies, duplex)?;
                }
                for path in &words {
                    crate::word::print_doc(path, &printer, copies)?;
                    docs += 1;
                }
            } else {
                for path in &selected {
                    let ext = path
                        .extension()
                        .map(|e| e.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    match ext.as_str() {
                        "pdf" => {
                            for img in crate::pdf_render::render_pdf(path, 300, None)? {
                                crate::printing::print_image_ex(&img, &printer, copies, duplex)?;
                                pages += 1;
                            }
                        }
                        "txt" => {
                            let text = crate::text_print::read_text_file(path)?;
                            for img in crate::text_print::layout_text_pages(&text) {
                                crate::printing::print_image_ex(&img, &printer, copies, duplex)?;
                                pages += 1;
                            }
                        }
                        _ => {
                            crate::word::print_doc(path, &printer, copies)?;
                            docs += 1;
                        }
                    }
                }
            }
            if docs == 0 {
                Ok(format!("已发送 {pages} 页到「{printer}」"))
            } else if pages == 0 {
                Ok(format!("已把 {docs} 个 Word 文档交给「{printer}」"))
            } else {
                Ok(format!("已发送 {pages} 页 + {docs} 个 Word 文档到「{printer}」"))
            }
        }));
    }
}

fn open_with_default(path: &std::path::Path) {
    let _ = std::process::Command::new("cmd.exe")
        .args(["/c", "start", "", &path.display().to_string()])
        .spawn();
}

/// 文件大小可读化。
fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
