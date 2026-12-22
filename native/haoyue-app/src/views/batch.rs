//! 批量工具：重命名、水印、格式转换、压缩优化、批量打印。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use haoyue_core::encode::{self, Format};
use image::RgbaImage;

use crate::app::{Toast, ToastKind};
use crate::task::{now_secs, Job};
use crate::theme::Palette;

pub const TABS: &[&str] = &["批量重命名", "去除水印", "格式转换", "体积优化", "批量打印"];

/// 重命名「照片」类型筛选的后缀。
const PHOTO_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "gif", "heic", "heif", "tif", "tiff",
];
/// 重命名「文档」类型筛选的后缀。
const DOC_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "csv", "rtf", "wps",
];

/// 单行重命名状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenameStatus {
    Ok,
    Same,
    Dup,
    Invalid,
    Exists,
}

impl RenameStatus {
    fn label(self) -> &'static str {
        match self {
            RenameStatus::Ok => "可重命名",
            RenameStatus::Same => "同名跳过",
            RenameStatus::Dup => "重名冲突",
            RenameStatus::Invalid => "名称无效",
            RenameStatus::Exists => "目标已存在",
        }
    }
}

fn ext_matches(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .map(|e| {
            let low = e.to_string_lossy().to_ascii_lowercase();
            exts.contains(&low.as_str())
        })
        .unwrap_or(false)
}

/// 文件名自然排序（数字段按数值比较，a2 < a10）。
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    while i < ab.len() && j < bb.len() {
        let (ca, cb) = (ab[i], bb[j]);
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let (si, sj) = (i, j);
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let na: u128 = a[si..i].parse().unwrap_or(0);
            let nb: u128 = b[sj..j].parse().unwrap_or(0);
            let ord = na.cmp(&nb).then_with(|| (i - si).cmp(&(j - sj)));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            if ca != cb {
                return ca.cmp(&cb);
            }
            i += 1;
            j += 1;
        }
    }
    (ab.len() - i).cmp(&(bb.len() - j))
}

/// Windows 非法文件名 / 保留名判断（不含扩展名的基名）。
fn invalid_stem(stem: &str) -> bool {
    let trimmed = stem.trim();
    if trimmed.is_empty() || trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return true;
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) < 0x20)
    {
        return true;
    }
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let upper = trimmed.to_ascii_uppercase();
    RESERVED.contains(&upper.as_str())
}

/// 水印九宫格位置（文档水印复用）。

pub struct BatchView {
    pub tab: usize,
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    // 通用
    dir: Option<PathBuf>,
    out_dir: String,
    note: String,
    job: Option<Job<Result<String, String>>>,
    // 重命名
    base: String,
    sep: String,
    start: u32,
    digits: u32,
    exts: String,
    /// 文件类型筛选：0 全部 / 1 照片 / 2 文档 / 3 自定义后缀
    rename_kind: usize,
    preview: Vec<(PathBuf, PathBuf)>,
    /// 逐行自定义新文件名（不含扩展名，空 = 按规则自动编号），与 preview 等长
    rename_custom: Vec<String>,
    // 批量来源（去水印 / 打印共用）
    picked_files: Vec<PathBuf>,
    // 去水印
    dw_rects: Vec<haoyue_core::dewatermark::NormRect>,
    dw_mode: usize,
    dw_strength: u8,
    dw_color: [u8; 3],
    /// 覆盖原文件（直接写回源路径，不另存「-无水印」）
    dw_overwrite: bool,
    dw_drag: Option<(f32, f32)>,
    dw_preview: Option<RgbaImage>,
    dw_tex: Option<egui::TextureHandle>,
    dw_preview_path: Option<PathBuf>,
    // 涂抹蒙版
    dw_tool: usize,
    dw_brush: f32,
    dw_strokes: Vec<haoyue_core::dewatermark::Stroke>,
    dw_stroke: Option<haoyue_core::dewatermark::Stroke>,
    dw_mask_tex: Option<egui::TextureHandle>,
    dw_mask_key: (usize, usize),
    // 格式转换
    fmt: usize,
    quality: u8,
    bg: [u8; 3],
    // 压缩
    cmp_quality: u8,
    cmp_edge: u32,
    // 打印
    printer: String,
    copies: u32,
    printers: Vec<String>,
    duplex: usize,
    /// 纸张：0 A4 / 1 B5 / 2 A5 / 3 A3 / 4 Letter / 5 4×6 英寸
    prn_paper: usize,
    /// 横向打印
    prn_landscape: bool,
    /// 边距：0 无边距 / 1 可打印区域（约 5mm）
    prn_margin: usize,
    /// 统一旋转角度：0/90/180/270
    prn_rotate: usize,
    /// 逐张旋转覆盖（路径 → 0..3，缺省用统一旋转）
    prn_rot_map: HashMap<PathBuf, usize>,
    /// 列表缩略图缓存
    thumbs: super::Thumbs,
}

impl Default for BatchView {
    fn default() -> Self {
        Self {
            tab: 0,
            pane_width: 340.0,
            dir: None,
            out_dir: String::new(),
            note: String::new(),
            job: None,
            base: "文件".to_owned(),
            sep: "-".to_owned(),
            start: 1,
            digits: 3,
            exts: "jpg,jpeg,png,webp,bmp,gif".to_owned(),
            rename_kind: 0,
            preview: Vec::new(),
            rename_custom: Vec::new(),
            picked_files: Vec::new(),
            dw_rects: Vec::new(),
            dw_mode: 0,
            dw_strength: 6,
            dw_color: [255, 255, 255],
            dw_overwrite: false,
            dw_drag: None,
            dw_preview: None,
            dw_tex: None,
            dw_preview_path: None,
            dw_tool: 0,
            dw_brush: 4.0,
            dw_strokes: Vec::new(),
            dw_stroke: None,
            dw_mask_tex: None,
            dw_mask_key: (0, 0),
            fmt: 0,
            quality: 92,
            bg: [255, 255, 255],
            cmp_quality: 80,
            cmp_edge: 0,
            printer: String::new(),
            copies: 1,
            printers: Vec::new(),
            duplex: 0,
            prn_paper: 0,
            prn_landscape: false,
            prn_margin: 0,
            prn_rotate: 0,
            prn_rot_map: HashMap::new(),
            thumbs: super::Thumbs::default(),
        }
    }
}

impl BatchView {
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        self.poll_job(toast, ctx);
        super::panel(ui, p, |ui| {
            super::page_header(ui, p, "批量工具", "批量重命名 · 去水印 · 格式转换 · 体积优化 · 批量打印");
            super::subnav(ui, p, TABS, &mut self.tab);
            super::divider(ui, p);
            ui.horizontal_top(|ui| {
                super::pane(ui, p, self.pane_width, |ui| match self.tab {
                    0 => self.ui_rename(ui, p, toast, ctx),
                    1 => self.ui_dewatermark(ui, p, toast, ctx),
                    2 => self.ui_convert(ui, p, toast, ctx),
                    3 => self.ui_optimize(ui, p, toast, ctx),
                    _ => self.ui_print(ui, p, toast, ctx),
                });
                super::pane_handle(ui, p, &mut self.pane_width);
                super::work(ui, p, |ui| self.ui_stage(ui, p));
            });
        });
    }

    /// 接收窗口拖放：重命名页接受文件夹，其余页接受图片文件。
    pub fn handle_dropped(&mut self, paths: &[PathBuf], ctx: &egui::Context) -> Option<String> {
        if self.tab == 0 {
            if let Some(dir) = paths.iter().find(|p| p.is_dir()) {
                self.dir = Some(dir.clone());
                if self.out_dir.is_empty() {
                    self.out_dir = dir.display().to_string();
                }
                self.refresh_preview();
                return Some(format!("重命名文件夹：{}", dir.display()));
            }
            return Some("重命名需要拖入一个文件夹".to_owned());
        }
        let mut n = 0usize;
        for path in paths {
            let ok = path
                .is_file()
                && path
                    .extension()
                    .map(|e| {
                        matches!(
                            e.to_string_lossy().to_ascii_lowercase().as_str(),
                            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif"
                        )
                    })
                    .unwrap_or(false);
            if !ok {
                continue;
            }
            if !self.picked_files.iter().any(|p| p == path) {
                self.picked_files.push(path.clone());
            }
            n += 1;
        }
        if n > 0 {
            self.dir = None;
            if self.tab == 1 {
                self.reset_dw_preview();
            }
            let _ = ctx;
            return Some(format!("已加入 {n} 张图片"));
        }
        None
    }

    fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn poll_job(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        match job.poll() {
            Some(result) => match result {
                Ok(msg) => {
                    self.note = msg;
                    toast.show(ctx, ToastKind::Ok, "处理完成");
                    self.refresh_preview();
                }
                Err(e) => {
                    self.note = e.clone();
                    toast.show(ctx, ToastKind::Err, e);
                }
            },
            None => {
                self.job = Some(job);
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
    }

    fn pick_folder(&mut self) -> bool {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.dir = Some(dir.clone());
            if self.out_dir.is_empty() {
                self.out_dir = dir.display().to_string();
            }
            // 换文件夹后不再使用之前「选择图片」留下的文件列表
            self.picked_files.clear();
            return true;
        }
        false
    }

    fn allowed_exts(&self) -> Vec<String> {
        self.exts
            .split([',', '，', ' '])
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// 批量来源图片（其他子功能用：按扩展名过滤）。
    fn files(&self) -> Vec<PathBuf> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let exts = self.allowed_exts();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .map(|e| exts.contains(&e.to_string_lossy().to_ascii_lowercase()))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        files
    }

    /// 重命名来源：按「文件类型」筛选，文件名自然排序。
    fn rename_files(&self) -> Vec<PathBuf> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let kind = self.rename_kind;
        let exts = self.allowed_exts();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| match kind {
                1 => ext_matches(p, PHOTO_EXTS),
                2 => ext_matches(p, DOC_EXTS),
                3 => p
                    .extension()
                    .map(|e| exts.contains(&e.to_string_lossy().to_ascii_lowercase()))
                    .unwrap_or(false),
                _ => true,
            })
            .collect();
        files.sort_by(|a, b| {
            natural_cmp(
                &a.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                &b.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            )
        });
        files
    }

    fn auto_stem(&self, i: usize) -> String {
        format!(
            "{}{}{}",
            self.base,
            self.sep,
            format!("{:0width$}", self.start + i as u32, width = self.digits as usize)
        )
    }

    /// 该行最终的新文件名（自定义名不含扩展名；留空按规则自动编号）。
    fn new_file_name(&self, i: usize, src: &Path) -> String {
        let custom = self
            .rename_custom
            .get(i)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let stem = if custom.is_empty() {
            self.auto_stem(i)
        } else {
            custom
        };
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default();
        if ext.is_empty() {
            stem
        } else {
            format!("{stem}.{ext}")
        }
    }

    /// 计算每行重命名状态（同名 / 重名冲突 / 名称无效 / 目标已存在）。
    fn rename_status(&self) -> Vec<RenameStatus> {
        let n = self.preview.len();
        let mut out = vec![RenameStatus::Ok; n];
        if n == 0 {
            return out;
        }
        let old_names: Vec<String> = self
            .preview
            .iter()
            .map(|(src, _)| {
                src.file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            })
            .collect();
        let new_names: Vec<String> = self
            .preview
            .iter()
            .enumerate()
            .map(|(i, (src, _))| self.new_file_name(i, src))
            .collect();
        let mut counts: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for name in &new_names {
            *counts.entry(name.to_ascii_lowercase()).or_insert(0) += 1;
        }
        for i in 0..n {
            let new_name = &new_names[i];
            let same = new_name == &old_names[i];
            let stem = new_name
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(new_name.as_str());
            if invalid_stem(stem) {
                out[i] = RenameStatus::Invalid;
                continue;
            }
            if counts
                .get(&new_name.to_ascii_lowercase())
                .copied()
                .unwrap_or(0)
                > 1
            {
                out[i] = RenameStatus::Dup;
                continue;
            }
            if same {
                out[i] = RenameStatus::Same;
                continue;
            }
            // 目标是其他源文件名：若对方也会腾出名字（链式改名）由两阶段临时名安全处理
            let is_other_old = old_names
                .iter()
                .enumerate()
                .any(|(j, old)| j != i && old.eq_ignore_ascii_case(new_name));
            if is_other_old {
                // 只有对方保持原名时才真正冲突
                let j = old_names
                    .iter()
                    .position(|old| old.eq_ignore_ascii_case(new_name))
                    .unwrap();
                let target_same = new_names[j].eq_ignore_ascii_case(&old_names[j]);
                if target_same {
                    out[i] = RenameStatus::Exists;
                }
                continue;
            }
            if let Some(dir) = &self.dir {
                if dir.join(new_name).exists() {
                    out[i] = RenameStatus::Exists;
                }
            }
        }
        out
    }

    fn refresh_preview(&mut self) {
        if self.tab != 0 {
            self.preview.clear();
            self.rename_custom.clear();
            return;
        }
        // 规则调整时保留用户逐行输入的自定义名称
        let old_custom: std::collections::HashMap<PathBuf, String> = self
            .preview
            .iter()
            .enumerate()
            .filter_map(|(i, (src, _))| {
                self.rename_custom
                    .get(i)
                    .filter(|c| !c.trim().is_empty())
                    .map(|c| (src.clone(), c.clone()))
            })
            .collect();
        let files = self.rename_files();
        self.preview.clear();
        self.rename_custom = files
            .iter()
            .map(|p| old_custom.get(p).cloned().unwrap_or_default())
            .collect();
        for (i, path) in files.iter().enumerate() {
            let name = self.new_file_name(i, path);
            self.preview.push((path.clone(), PathBuf::from(name)));
        }
    }

    // ---------- 重命名 ----------

    fn ui_rename(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        super::section_title(ui, p, "重命名规则");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择文件夹…").clicked() {
                self.pick_folder();
                self.refresh_preview();
            }
            if super::icon_button(ui, p, "刷新预览").clicked() {
                self.refresh_preview();
            }
        });
        super::hint(
            ui,
            p,
            &self
                .dir
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_else(|| "未选择文件夹".to_owned()),
        );
        super::divider(ui, p);
        super::form_row(ui, p, "文件类型", |ui| {
            let labels = ["全部文件", "照片", "文档", "自定义后缀"];
            egui::ComboBox::from_id_salt("batch-rename-kind")
                .width(130.0)
                .selected_text(labels[self.rename_kind.min(3)])
                .show_ui(ui, |ui| {
                    for (i, name) in labels.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.rename_kind, i, *name)
                            .changed()
                        {
                            self.refresh_preview();
                        }
                    }
                });
        });
        if self.rename_kind == 3 {
            super::form_row(ui, p, "自定义后缀", |ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut self.exts).desired_width(170.0))
                    .changed()
                {
                    self.refresh_preview();
                }
            });
            super::hint(ui, p, "多个后缀用逗号分隔，如 jpg,png,pdf");
        }
        super::form_row(ui, p, "基础名称", |ui| {
            if ui
                .add(egui::TextEdit::singleline(&mut self.base).desired_width(120.0))
                .changed()
            {
                self.refresh_preview();
            }
        });
        super::form_row(ui, p, "分隔符", |ui| {
            if ui
                .add(egui::TextEdit::singleline(&mut self.sep).desired_width(40.0))
                .changed()
            {
                self.refresh_preview();
            }
        });
        super::form_row(ui, p, "起始序号", |ui| {
            if ui
                .add(egui::DragValue::new(&mut self.start).range(0..=99999))
                .changed()
            {
                self.refresh_preview();
            }
        });
        super::form_row(ui, p, "位数", |ui| {
            if ui
                .add(egui::DragValue::new(&mut self.digits).range(1..=8))
                .changed()
            {
                self.refresh_preview();
            }
        });
        super::hint(
            ui,
            p,
            &format!(
                "示例：{}{}{}",
                self.base,
                self.sep,
                format!("{:0width$}", self.start, width = self.digits as usize)
            ),
        );
        super::hint(
            ui,
            p,
            "右侧可直接逐行修改新文件名（留空按规则编号）；重名冲突、无效或已存在的行执行时自动跳过。",
        );
        super::divider(ui, p);
        ui.horizontal(|ui| {
            if super::icon_button(ui, p, "清空").clicked() {
                self.dir = None;
                self.preview.clear();
                self.rename_custom.clear();
            }
            if super::primary_button_enabled(
                ui,
                p,
                !self.preview.is_empty()
                    && self.rename_status().iter().any(|s| *s == RenameStatus::Ok)
                    && !self.busy(),
                "执行重命名",
            )
            .clicked()
            {
                self.run_rename(toast, ctx);
            }
        });
        if self.busy() {
            super::busy_row(ui, p, "处理中…");
        }
        if !self.note.is_empty() {
            super::hint(ui, p, &self.note);
        }
    }

    fn run_rename(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let dir = match &self.dir {
            Some(d) => d.clone(),
            None => return,
        };
        let statuses = self.rename_status();
        let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut skipped_pre = 0usize;
        for (i, (src, _)) in self.preview.iter().enumerate() {
            match statuses.get(i).copied().unwrap_or(RenameStatus::Ok) {
                RenameStatus::Ok => {
                    let dst = self.new_file_name(i, src);
                    pairs.push((src.clone(), dir.join(dst)));
                }
                _ => skipped_pre += 1,
            }
        }
        if pairs.is_empty() {
            toast.show(ctx, ToastKind::Info, "没有可重命名的文件");
            return;
        }
        let now = now_secs();
        self.job = Some(Job::spawn("批量重命名", now, move || {
            let mut done = 0usize;
            let mut skipped = skipped_pre;
            // 先重命名到临时名，避免 A→B 与 B→C 目标冲突
            let mut temp: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::new();
            for (i, (src, dst)) in pairs.iter().enumerate() {
                let tmp = dir.join(format!(".haoyue-rename-{}-{i}.tmp", std::process::id()));
                match std::fs::rename(src, &tmp) {
                    Ok(()) => temp.push((tmp, dst.clone(), src.clone())),
                    Err(_) => skipped += 1,
                }
            }
            for (tmp, dst, src) in temp {
                if dst.exists() {
                    let _ = std::fs::rename(&tmp, &src);
                    skipped += 1;
                    continue;
                }
                match std::fs::rename(&tmp, &dst) {
                    Ok(()) => done += 1,
                    Err(_) => {
                        let _ = std::fs::rename(&tmp, &src);
                        skipped += 1;
                    }
                }
            }
            Ok(format!("已重命名 {done} 个文件，跳过 {skipped} 个"))
        }));
        let _ = toast;
        let _ = ctx;
    }

    // ---------- 去除水印 ----------

    fn ui_dewatermark(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        super::section_title(ui, p, "去水印设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择文件夹…").clicked() {
                self.pick_folder();
                self.reset_dw_preview();
            }
            if super::icon_button(ui, p, "选择图片…").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                    .pick_files()
                {
                    self.picked_files = files;
                    self.reset_dw_preview();
                }
            }
            if super::icon_button(ui, p, "清空").clicked() {
                self.picked_files.clear();
                self.dir = None;
                self.reset_dw_preview();
            }
        });
        super::hint(ui, p, &self.source_label());
        super::divider(ui, p);
        super::form_row(ui, p, "处理方式", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in haoyue_core::dewatermark::Mode::labels().iter().enumerate() {
                    ui.selectable_value(&mut self.dw_mode, i, *name);
                }
            });
        });
        super::slider_row(ui, p, "强度", |ui| {
            ui.add(egui::Slider::new(&mut self.dw_strength, 1..=10));
        });
        if haoyue_core::dewatermark::Mode::from_index(self.dw_mode)
            == haoyue_core::dewatermark::Mode::Fill
        {
            super::form_row(ui, p, "覆盖颜色", |ui| {
                let mut color =
                    egui::Color32::from_rgb(self.dw_color[0], self.dw_color[1], self.dw_color[2]);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    self.dw_color = [color.r(), color.g(), color.b()];
                }
            });
        }
        super::hint(ui, p, "在右侧预览图上框选或涂抹水印；选区与蒙版按比例应用到全部图片");
        super::divider(ui, p);
        super::form_row(ui, p, "工具", |ui| {
            for (i, name) in ["框选", "涂抹", "擦除"].iter().enumerate() {
                ui.selectable_value(&mut self.dw_tool, i, *name);
            }
        });
        if self.dw_tool != 0 {
            super::slider_row(ui, p, "笔刷粗细", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.dw_brush, 1.0..=20.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
            });
        }
        super::toolbar(ui, |ui| {
            if super::icon_button_enabled(ui, p, !self.dw_rects.is_empty(), "撤销上一处")
                .clicked()
            {
                self.dw_rects.pop();
            }
            if super::icon_button_enabled(ui, p, !self.dw_rects.is_empty(), "清空框选")
                .clicked()
            {
                self.dw_rects.clear();
            }
            if super::icon_button_enabled(ui, p, !self.dw_strokes.is_empty(), "清空涂抹")
                .clicked()
            {
                self.dw_strokes.clear();
                self.dw_mask_tex = None;
            }
            super::hint(
                ui,
                p,
                &format!(
                    "框选 {} 处 · 涂抹 {} 笔",
                    self.dw_rects.len(),
                    self.dw_strokes.len()
                ),
            );
        });
        super::divider(ui, p);
        super::form_row(ui, p, "输出到", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.out_dir)
                    .desired_width(100.0)
                    .interactive(!self.dw_overwrite),
            );
            if super::icon_button_enabled(ui, p, !self.dw_overwrite, "浏览…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.out_dir = dir.display().to_string();
                }
            }
        });
        if ui.checkbox(&mut self.dw_overwrite, "覆盖原文件").changed() {
            self.note.clear();
        }
        super::hint(
            ui,
            p,
            if self.dw_overwrite {
                "处理结果直接写回原文件（原图将被替换，BMP/GIF 会另存为 PNG）"
            } else {
                "输出文件加「-无水印」后缀，原文件不做任何改动"
            },
        );
        let can = !self.busy()
            && (!self.dw_rects.is_empty() || !self.dw_strokes.is_empty())
            && (self.dw_overwrite || !self.out_dir.is_empty())
            && !self.source_files().is_empty();
        if super::primary_button_enabled(ui, p, can, "开始去水印").clicked() {
            self.run_dewatermark(toast, ctx);
        }
        if self.busy() {
            super::busy_row(ui, p, "处理中…");
        }
        if !self.note.is_empty() {
            super::hint(ui, p, &self.note);
        }
    }

    fn reset_dw_preview(&mut self) {
        self.dw_preview_path = None;
        self.dw_preview = None;
        self.dw_tex = None;
        self.dw_mask_tex = None;
        self.dw_mask_key = (0, 0);
        self.dw_rects.clear();
        self.dw_strokes.clear();
        self.dw_stroke = None;
        self.dw_drag = None;
    }

    /// 某张图片实际使用的旋转档位（逐张覆盖优先于统一旋转）。
    fn prn_rotation(&self, path: &Path) -> usize {
        self.prn_rot_map
            .get(path)
            .copied()
            .unwrap_or(self.prn_rotate)
    }

    fn source_files(&self) -> Vec<PathBuf> {
        if !self.picked_files.is_empty() {
            self.picked_files.clone()
        } else {
            self.files()
        }
    }

    fn source_label(&self) -> String {
        if !self.picked_files.is_empty() {
            return format!("已选择 {} 张图片", self.picked_files.len());
        }
        self.dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| "未选择来源".to_owned())
    }

    /// 预览图（第一张，限边 900）及其纹理。
    fn ensure_dw_preview(&mut self, ctx: &egui::Context) {
        if self.dw_tex.is_some() {
            return;
        }
        let Some(first) = self.source_files().into_iter().next() else {
            return;
        };
        if self.dw_preview_path.as_ref() != Some(&first) || self.dw_preview.is_none() {
            match encode::load(&first) {
                Ok(img) => {
                    let preview = encode::limit_edge(&img, 900);
                    self.dw_preview = Some(preview);
                    self.dw_preview_path = Some(first);
                }
                Err(e) => {
                    self.note = e;
                    return;
                }
            }
        }
        if let Some(img) = &self.dw_preview {
            super::photo::set_texture_public(ctx, &mut self.dw_tex, "dw-preview", img);
        }
    }

    fn run_dewatermark(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        use haoyue_core::dewatermark;
        let files = self.source_files();
        if files.is_empty() {
            toast.show(ctx, ToastKind::Err, "没有可处理的图片");
            return;
        }
        let out_dir = PathBuf::from(&self.out_dir);
        let overwrite = self.dw_overwrite;
        let rects = self.dw_rects.clone();
        let strokes = self.dw_strokes.clone();
        let mode = dewatermark::Mode::from_index(self.dw_mode);
        let strength = self.dw_strength;
        let color = self.dw_color;
        self.job = Some(Job::spawn("批量去水印", now_secs(), move || {
            let mut done = 0;
            for path in files {
                let Ok(img) = encode::load(&path) else {
                    continue;
                };
                let mut out = img;
                // 涂抹按比例重放到每张图的实际尺寸
                let mask = if strokes.is_empty() {
                    None
                } else {
                    Some(dewatermark::rasterize_mask(
                        out.width(),
                        out.height(),
                        &strokes,
                    ))
                };
                dewatermark::apply(&mut out, &rects, mask.as_deref(), mode, strength, color);
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                // BMP/GIF 无对应编码器，统一落到 PNG
                let (fmt, ext_out) = match ext.as_str() {
                    "jpg" | "jpeg" => (Format::Jpeg, "jpg"),
                    "webp" => (Format::WebP, "webp"),
                    _ => (Format::Png, "png"),
                };
                let can_overwrite =
                    overwrite && matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp");
                let target = if can_overwrite {
                    path.clone()
                } else {
                    out_dir.join(format!("{stem}-无水印.{ext_out}"))
                };
                if encode::save(&target, &out, fmt, 92, 300, [255, 255, 255]).is_ok() {
                    done += 1;
                }
            }
            Ok(format!("已处理 {done} 张图片"))
        }));
    }

    // ---------- 格式转换 ----------

    fn ui_convert(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        super::section_title(ui, p, "转换设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择文件夹…").clicked() {
                self.pick_folder();
            }
        });
        super::hint(ui, p, &self.source_label());
        super::divider(ui, p);
        super::form_row(ui, p, "目标格式", |ui| {
            egui::ComboBox::from_id_salt("batch-fmt")
                .width(140.0)
                .selected_text(["JPG", "PNG", "WebP", "PDF"][self.fmt.min(3)])
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.fmt, 0, "JPG（体积小）");
                    ui.selectable_value(&mut self.fmt, 1, "PNG（无损）");
                    ui.selectable_value(&mut self.fmt, 2, "WebP（无损）");
                    ui.selectable_value(&mut self.fmt, 3, "PDF（合并为一个文档）");
                });
        });
        if self.fmt != 1 && self.fmt != 3 {
            super::slider_row(ui, p, "质量", |ui| {
                ui.add(egui::Slider::new(&mut self.quality, 50..=100));
            });
        }
        if self.fmt == 3 {
            super::hint(ui, p, "按文件顺序把全部图片合并输出为「合并输出.pdf」");
        }
        super::form_row(ui, p, "透明填充", |ui| {
            let mut bg = egui::Color32::from_rgb(self.bg[0], self.bg[1], self.bg[2]);
            if ui.color_edit_button_srgba(&mut bg).changed() {
                self.bg = [bg.r(), bg.g(), bg.b()];
            }
        });
        super::form_row(ui, p, "输出到", |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.out_dir).desired_width(100.0));
            if super::icon_button(ui, p, "浏览…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.out_dir = dir.display().to_string();
                }
            }
        });
        super::divider(ui, p);
        if super::primary_button_enabled(
            ui,
            p,
            !self.busy() && !self.out_dir.is_empty(),
            "开始转换",
        )
        .clicked()
        {
            self.run_convert(toast, ctx);
        }
        if self.busy() {
            super::busy_row(ui, p, "处理中…");
        }
        if !self.note.is_empty() {
            super::hint(ui, p, &self.note);
        }
    }

    fn run_convert(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let files = self.source_files();
        if files.is_empty() {
            toast.show(ctx, ToastKind::Err, "所选文件夹没有可转换的图片");
            return;
        }
        let out_dir = PathBuf::from(&self.out_dir);
        let fmt = self.fmt;
        let quality = self.quality;
        let bg = self.bg;
        let merge = fmt == 3;
        let now = now_secs();
        self.job = Some(Job::spawn("格式转换", now, move || {
            let mut done = 0;
            let mut pages = Vec::new();
            for path in files {
                let Ok(img) = encode::load(&path) else {
                    continue;
                };
                let ext = match fmt {
                    0 => "jpg",
                    1 => "png",
                    2 => "webp",
                    _ => "pdf",
                };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                if merge {
                    pages.push(img);
                    done += 1;
                    continue;
                }
                let target = out_dir.join(format!("{stem}.{ext}"));
                let format = match ext {
                    "png" => Format::Png,
                    "webp" => Format::WebP,
                    _ => Format::Jpeg,
                };
                if encode::save(&target, &img, format, quality, 300, bg).is_ok() {
                    done += 1;
                }
            }
            if merge {
                if pages.is_empty() {
                    return Err("没有可转换的图片".to_owned());
                }
                let bytes = crate::pdf::images_to_pdf(&pages, 300.0)?;
                let target = out_dir.join("合并输出.pdf");
                std::fs::write(&target, bytes).map_err(|e| format!("写入 PDF 失败：{e}"))?;
            }
            Ok(format!("已转换 {done} 张图片"))
        }));
    }

    // ---------- 压缩优化 ----------

    fn ui_optimize(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        super::section_title(ui, p, "压缩设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择文件夹…").clicked() {
                self.pick_folder();
            }
        });
        super::hint(ui, p, &self.source_label());
        super::divider(ui, p);
        super::slider_row(ui, p, "JPEG 质量", |ui| {
            ui.add(egui::Slider::new(&mut self.cmp_quality, 50..=100));
        });
        super::form_row(ui, p, "最长边", |ui| {
            egui::ComboBox::from_id_salt("batch-edge")
                .width(170.0)
                .selected_text(if self.cmp_edge == 0 {
                    "不限制".to_owned()
                } else {
                    format!("{}px", self.cmp_edge)
                })
                .show_ui(ui, |ui| {
                    for (v, label) in [
                        (0u32, "不限制（保持原尺寸）"),
                        (3840, "4K（3840px）"),
                        (2560, "2K（2560px）"),
                        (1920, "1080P（1920px）"),
                        (1280, "720P（1280px）"),
                    ] {
                        ui.selectable_value(&mut self.cmp_edge, v, label);
                    }
                });
        });
        super::form_row(ui, p, "输出到", |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.out_dir).desired_width(100.0));
            if super::icon_button(ui, p, "浏览…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.out_dir = dir.display().to_string();
                }
            }
        });
        super::hint(ui, p, "缩放仅在超限时等比缩小，绝不放大");
        super::divider(ui, p);
        if super::primary_button_enabled(
            ui,
            p,
            !self.busy() && !self.out_dir.is_empty(),
            "开始压缩",
        )
        .clicked()
        {
            self.run_optimize(toast, ctx);
        }
        if self.busy() {
            super::busy_row(ui, p, "处理中…");
        }
        if !self.note.is_empty() {
            super::hint(ui, p, &self.note);
        }
    }

    fn run_optimize(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let files = self.source_files();
        if files.is_empty() {
            toast.show(ctx, ToastKind::Err, "所选文件夹没有图片");
            return;
        }
        let out_dir = PathBuf::from(&self.out_dir);
        let quality = self.cmp_quality;
        let edge = self.cmp_edge;
        let now = now_secs();
        self.job = Some(Job::spawn("压缩优化", now, move || {
            let mut done = 0;
            let mut before_total = 0u64;
            let mut after_total = 0u64;
            for path in files {
                let Ok(img) = encode::load(&path) else {
                    continue;
                };
                let img = if edge > 0 {
                    encode::limit_edge(&img, edge)
                } else {
                    img
                };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                let target = out_dir.join(format!("{stem}.jpg"));
                before_total += std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if encode::save(&target, &img, Format::Jpeg, quality, 300, [255, 255, 255]).is_ok() {
                    after_total += std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
                    done += 1;
                }
            }
            Ok(format!(
                "已压缩 {done} 张：{:.1} MB → {:.1} MB",
                before_total as f64 / 1048576.0,
                after_total as f64 / 1048576.0
            ))
        }));
    }

    // ---------- 批量打印 ----------

    fn ui_print(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        if self.printers.is_empty() {
            self.printers = crate::printing::printers();
            if self.printer.is_empty() {
                self.printer = crate::printing::default_printer();
            }
        }
        super::section_title(ui, p, "打印设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择文件夹…").clicked() {
                self.pick_folder();
            }
            if super::icon_button(ui, p, "选择图片…").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                    .pick_files()
                {
                    self.picked_files = files;
                }
            }
        });
        super::hint(ui, p, &self.source_label());
        super::divider(ui, p);
        super::form_row(ui, p, "打印机", |ui| {
            egui::ComboBox::from_id_salt("batch-printer")
                .width(150.0)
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
            if super::icon_button(ui, p, "刷新").clicked() {
                self.printers = crate::printing::printers();
            }
        });
        super::form_row(ui, p, "纸张", |ui| {
            let labels = ["A4（210×297）", "B5（182×257）", "A5（148×210）", "A3（297×420）", "Letter", "4×6 照片纸"];
            egui::ComboBox::from_id_salt("batch-prn-paper")
                .width(140.0)
                .selected_text(labels[self.prn_paper.min(5)])
                .show_ui(ui, |ui| {
                    for (i, name) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.prn_paper, i, *name);
                    }
                });
        });
        super::form_row(ui, p, "方向", |ui| {
            ui.selectable_value(&mut self.prn_landscape, false, "竖向");
            ui.selectable_value(&mut self.prn_landscape, true, "横向");
        });
        super::form_row(ui, p, "边距", |ui| {
            ui.selectable_value(&mut self.prn_margin, 0, "无边距");
            ui.selectable_value(&mut self.prn_margin, 1, "可打印区域（约 5mm）");
        });
        super::form_row(ui, p, "旋转", |ui| {
            for (i, name) in ["0°", "90°", "180°", "270°"].iter().enumerate() {
                ui.selectable_value(&mut self.prn_rotate, i, *name);
            }
        });
        if self.prn_rot_map.is_empty() {
            super::hint(ui, p, "逐张微调：右侧列表每行的「旋转 90°」可单独覆盖统一角度");
        } else {
            ui.horizontal(|ui| {
                super::hint(
                    ui,
                    p,
                    &format!("已逐张调整 {} 张（优先于统一旋转）", self.prn_rot_map.len()),
                );
                if super::icon_button(ui, p, "清除逐张旋转").clicked() {
                    self.prn_rot_map.clear();
                }
            });
        }
        super::form_row(ui, p, "每份", |ui| {
            ui.add(egui::DragValue::new(&mut self.copies).range(1..=99));
        });
        super::form_row(ui, p, "单双面", |ui| {
            for (i, name) in crate::printing::Duplex::labels().iter().enumerate() {
                ui.selectable_value(&mut self.duplex, i, *name);
            }
        });
        super::divider(ui, p);
        let files = self.source_files();
        let can_print = !self.busy() && !self.printer.is_empty() && !files.is_empty();
        if super::primary_button_enabled(ui, p, can_print, "开始打印").clicked() {
            if files.is_empty() {
                toast.show(ctx, ToastKind::Err, "没有可打印的图片");
            } else {
                let printer = self.printer.clone();
                let copies = self.copies;
                let duplex = crate::printing::Duplex::from_index(self.duplex);
                let (pw, ph) = print_paper_mm(self.prn_paper, self.prn_landscape);
                let margin_mm = if self.prn_margin == 1 { 5.0 } else { 0.0 };
                let page_rots: Vec<(PathBuf, u32)> = files
                    .iter()
                    .map(|f| (f.clone(), self.prn_rotation(f) as u32 * 90))
                    .collect();
                let now = now_secs();
                self.job = Some(Job::spawn("批量打印", now, move || {
                    // 按纸张盒式生成页面：300DPI 像素尺寸对应实际纸张物理尺寸
                    let px_per_mm = 300.0 / 25.4;
                    let page_w = ((pw * px_per_mm).round() as u32).max(1);
                    let page_h = ((ph * px_per_mm).round() as u32).max(1);
                    let mut pages: Vec<RgbaImage> = Vec::new();
                    let mut skipped = 0usize;
                    for (path, rotate) in &page_rots {
                        match encode::load(path) {
                            Ok(img) => pages.push(compose_print_page(
                                &img, page_w, page_h, *rotate, margin_mm,
                            )),
                            Err(_) => skipped += 1,
                        }
                    }
                    if pages.is_empty() {
                        return Err(format!("没有可打印的图片（跳过 {skipped} 个）"));
                    }
                    let n = pages.len();
                    crate::printing::print_images(&pages, &printer, copies, duplex)?;
                    let mut msg = format!("已发送 {n} 页到「{printer}」");
                    if skipped > 0 {
                        msg.push_str(&format!("（跳过 {skipped} 个）"));
                    }
                    Ok(msg)
                }));
            }
        }
        if self.busy() {
            super::busy_row(ui, p, "正在发送打印任务…");
        }
        if !self.note.is_empty() {
            super::hint(ui, p, &self.note);
        }
    }

    // ---------- 右侧文件列表 ----------

    fn ui_stage(&mut self, ui: &mut egui::Ui, p: &Palette) {
        // 去水印页：右侧是带框选交互的预览图
        if self.tab == 1 {
            self.dw_stage(ui, p);
            return;
        }
        let title = match self.tab {
            0 => "重命名预览",
            1 => "待去除水印图片",
            2 => "待转换图片",
            3 => "待压缩图片",
            _ => "待打印图片",
        };
        let count = if self.tab == 0 {
            self.preview.len()
        } else {
            self.source_files().len()
        };
        ui.horizontal(|ui| {
            super::section_title(ui, p, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                super::chip(
                    ui,
                    p,
                    &format!("{count} 项"),
                    if count == 0 { p.text_dim } else { p.accent },
                );
            });
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.tab == 0 {
                    if self.preview.is_empty() {
                        super::empty_state(ui, p, "暂无重命名预览", "先在左侧选择文件夹");
                        return;
                    }
                    let statuses = self.rename_status();
                    let snapshot: Vec<(String, String, String, RenameStatus)> = self
                        .preview
                        .iter()
                        .enumerate()
                        .map(|(i, (src, _))| {
                            let old = src
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let custom = self.rename_custom.get(i).cloned().unwrap_or_default();
                            let new_name = self.new_file_name(i, src);
                            (
                                old,
                                custom,
                                new_name,
                                statuses.get(i).copied().unwrap_or(RenameStatus::Ok),
                            )
                        })
                        .collect();
                    let mut edited: Option<(usize, String)> = None;
                    let preview_paths: Vec<PathBuf> = self
                        .preview
                        .iter()
                        .map(|(src, _)| src.clone())
                        .collect();
                    super::table(
                        ui,
                        p,
                        &["缩略图", "序号", "原文件名", "新文件名（可编辑）", "状态"],
                        snapshot.len(),
                        |ui, i| {
                            let (old, custom, _new_name, status) = &snapshot[i];
                            let tex = self.thumbs.get_at(ui.ctx(), &preview_paths[i], i);
                            super::thumb_cell(ui, p, tex);
                            super::cell_dim(ui, p, format!("{:02}", i + 1));
                            super::cell_dim(ui, p, super::elide(old, 26));
                            let mut txt = custom.clone();
                            let ext = old.rsplit_once('.').map(|(_, e)| format!(".{e}")).unwrap_or_default();
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut txt)
                                            .desired_width(150.0)
                                            .hint_text(format!("{}{}", self.auto_stem(i), ext)),
                                    )
                                    .changed()
                                {
                                    edited = Some((i, txt.clone()));
                                }
                                ui.label(
                                    egui::RichText::new(&ext)
                                        .size(crate::theme::fs::SMALL)
                                        .color(p.text_dim),
                                );
                            });
                            let color = match status {
                                RenameStatus::Ok => p.green,
                                RenameStatus::Same => p.text_dim,
                                _ => p.danger,
                            };
                            ui.label(
                                egui::RichText::new(status.label())
                                    .size(crate::theme::fs::SMALL)
                                    .color(color),
                            );
                        },
                    );
                    if let Some((i, txt)) = edited {
                        if let Some(c) = self.rename_custom.get_mut(i) {
                            *c = txt;
                        }
                        self.refresh_preview();
                    }
                } else if self.tab == 4 {
                    let files = self.source_files();
                    if files.is_empty() {
                        super::empty_state(ui, p, "尚未选择图片", "先选择文件夹或图片，再执行批处理");
                        return;
                    }
                    let rows: Vec<(String, usize, bool)> = files
                        .iter()
                        .map(|f| {
                            (
                                f.file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default(),
                                self.prn_rotation(f),
                                self.prn_rot_map.contains_key(f),
                            )
                        })
                        .collect();
                    // 0..=3 设为该档，4 表示清除逐张覆盖
                    let mut action: Option<(usize, usize)> = None;
                    super::table(
                        ui,
                        p,
                        &["缩略图", "序号", "文件名", "旋转", "操作"],
                        rows.len(),
                        |ui, i| {
                            let (name, rot, overridden) = &rows[i];
                            let tex = self.thumbs.get_at(ui.ctx(), &files[i], i);
                            super::thumb_cell(ui, p, tex);
                            super::cell_dim(ui, p, format!("{:02}", i + 1));
                            super::cell(ui, p, super::elide(name, 36));
                            ui.label(
                                egui::RichText::new(format!("{}°", rot * 90))
                                    .size(crate::theme::fs::SMALL)
                                    .color(if *overridden { p.accent } else { p.text_dim }),
                            );
                            ui.horizontal(|ui| {
                                if super::icon_button(ui, p, "旋转 90°").clicked() {
                                    action = Some((i, (rot + 1) % 4));
                                }
                                if *overridden && super::icon_button(ui, p, "重置").clicked() {
                                    action = Some((i, 4));
                                }
                            });
                        },
                    );
                    if let Some((i, v)) = action {
                        if let Some(path) = files.get(i) {
                            if v >= 4 {
                                self.prn_rot_map.remove(path);
                            } else {
                                self.prn_rot_map.insert(path.clone(), v);
                            }
                        }
                    }
                } else {
                    let files = self.source_files();
                    if files.is_empty() {
                        super::empty_state(ui, p, "尚未选择图片", "先选择文件夹或图片，再执行批处理");
                        return;
                    }
                    super::table(
                        ui,
                        p,
                        &["缩略图", "序号", "文件名"],
                        files.len(),
                        |ui, i| {
                            let tex = self.thumbs.get_at(ui.ctx(), &files[i], i);
                            super::thumb_cell(ui, p, tex);
                            super::cell_dim(ui, p, format!("{:02}", i + 1));
                            super::cell(
                                ui,
                                p,
                                super::elide(
                                    &files[i]
                                        .file_name()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                    40,
                                ),
                            );
                        },
                    );
                }
            });
    }

    /// 去水印预览：框选 / 涂抹 / 擦除 + 选区与蒙版叠加显示。
    fn dw_stage(&mut self, ui: &mut egui::Ui, p: &Palette) {
        use haoyue_core::dewatermark::{NormRect, Stroke};

        let ctx = ui.ctx().clone();
        self.ensure_dw_preview(&ctx);
        super::hint(
            ui,
            p,
            match self.dw_tool {
                0 => "在预览图上拖拽框选水印区域",
                1 => "按住左键涂抹水印区域",
                _ => "按住左键擦掉多余的涂抹",
            },
        );
        let Some(tex) = self.dw_tex.clone() else {
            super::empty_state(ui, p, "先选择图片或文件夹", "选择后可在预览图上框选或涂抹水印");
            return;
        };
        let size = tex.size_vec2();
        let avail = ui.available_size() - egui::vec2(0.0, 8.0);
        let scale = (avail.x / size.x).min(avail.y / size.y).min(1.0);
        let draw = size * scale;
        let (rect, resp) = ui.allocate_exact_size(draw, egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect.expand(2.0), 6.0, p.card);
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        let norm = |pos: egui::Pos2| -> (f32, f32) {
            (
                ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
                ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
            )
        };

        // ---- 涂抹 / 擦除 ----
        if self.dw_tool != 0 {
            let erase = self.dw_tool == 2;
            let radius = self.dw_brush as f32 / 200.0; // 滑块为直径百分比
            let down = resp.is_pointer_button_down_on() || resp.dragged() || resp.drag_started();
            let primary_down = ui.ctx().input(|i| i.pointer.primary_down());
            let pos = resp
                .interact_pointer_pos()
                .or_else(|| ui.ctx().pointer_hover_pos());
            // 已在绘制且按键仍按下时继续（允许拖出图像边界，坐标会被钳制）
            if (down || (self.dw_stroke.is_some() && primary_down)) && pos.is_some() {
                let (x, y) = norm(pos.unwrap());
                match self.dw_stroke.as_mut() {
                    Some(s) => s.push(x, y),
                    None => {
                        let mut s = Stroke::new(erase, radius);
                        s.push(x, y);
                        self.dw_stroke = Some(s);
                    }
                }
            } else if let Some(s) = self.dw_stroke.take() {
                if !s.is_empty() {
                    self.dw_strokes.push(s);
                }
            }
        }

        // ---- 蒙版叠加 ----
        self.refresh_dw_mask(&ctx);
        if let Some(mtex) = self.dw_mask_tex.clone() {
            ui.painter().image(
                mtex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }

        // ---- 框选 ----
        if self.dw_tool == 0 {
            if let Some(pos) = resp.interact_pointer_pos() {
                if resp.drag_started() {
                    self.dw_drag = Some(norm(pos));
                }
            }
        }
        let mut boxes = Vec::new();
        for r in &self.dw_rects {
            boxes.push(egui::Rect::from_min_size(
                egui::pos2(rect.left() + r.x * rect.width(), rect.top() + r.y * rect.height()),
                egui::vec2(r.w * rect.width(), r.h * rect.height()),
            ));
        }
        if self.dw_tool == 0 {
            if let (Some(start), Some(pos)) = (self.dw_drag, resp.interact_pointer_pos()) {
                let cur = norm(pos);
                let nr = NormRect::from_drag(start.0, start.1, cur.0, cur.1);
                boxes.push(egui::Rect::from_min_size(
                    egui::pos2(rect.left() + nr.x * rect.width(), rect.top() + nr.y * rect.height()),
                    egui::vec2(nr.w * rect.width(), nr.h * rect.height()),
                ));
                if resp.drag_stopped() {
                    if nr.w > 0.005 && nr.h > 0.005 {
                        self.dw_rects.push(nr);
                    }
                    self.dw_drag = None;
                }
            } else if resp.drag_stopped() {
                self.dw_drag = None;
            }
        } else if self.dw_drag.is_some() {
            self.dw_drag = None;
        }
        for r in boxes {
            ui.painter().rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(37, 99, 235, 70));
            ui.painter().rect_stroke(
                r,
                0.0,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(37, 99, 235)),
                egui::StrokeKind::Inside,
            );
        }

        // 笔刷光标
        if self.dw_tool != 0 {
            if let Some(pos) = resp.hover_pos().filter(|p| rect.contains(*p)) {
                let rpx = self.dw_brush as f32 / 200.0 * rect.width().min(rect.height());
                ui.painter().circle_stroke(
                    pos,
                    rpx,
                    egui::Stroke::new(1.2_f32, egui::Color32::WHITE),
                );
                ui.painter().circle_stroke(
                    pos,
                    rpx + 1.0,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_black_alpha(120)),
                );
            }
        }

        super::hint(ui, p, &format!(
            "{} 处框选 · {} 笔涂抹 · {}",
            self.dw_rects.len(),
            self.dw_strokes.len(),
            self.dw_preview_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        ));
    }

    /// 按当前笔画重建蒙版贴图（涂抹中每帧更新，静止时不重算）。
    fn refresh_dw_mask(&mut self, ctx: &egui::Context) {
        let key = (
            self.dw_strokes.len(),
            self.dw_stroke.as_ref().map(|s| s.points.len()).unwrap_or(0),
        );
        if self.dw_mask_key == key && (self.dw_mask_tex.is_some() || key == (0, 0)) {
            return;
        }
        self.dw_mask_key = key;
        let Some((w, h)) = self.dw_preview.as_ref().map(|i| i.dimensions()) else {
            return;
        };
        let mut strokes = self.dw_strokes.clone();
        if let Some(cur) = &self.dw_stroke {
            strokes.push(cur.clone());
        }
        if strokes.is_empty() {
            self.dw_mask_tex = None;
            return;
        }
        let mask = haoyue_core::dewatermark::rasterize_mask(w, h, &strokes);
        // 直接生成半透明蓝色叠加图（egui 用预乘 alpha，直接绘制即可）
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for m in mask {
            let a = (m as f32 * 0.47) as u8;
            pixels.push(egui::Color32::from_rgba_unmultiplied(37, 99, 235, a));
        }
        let img = egui::ColorImage {
            size: [w as usize, h as usize],
            pixels,
            source_size: egui::vec2(w as f32, h as f32),
        };
        match &mut self.dw_mask_tex {
            Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
            None => {
                self.dw_mask_tex = Some(ctx.load_texture("dw-mask", img, egui::TextureOptions::LINEAR));
            }
        }
    }
}

/// 批量打印纸张尺寸（毫米，按方向是否横向换算）。
fn print_paper_mm(idx: usize, landscape: bool) -> (f32, f32) {
    let (w, h) = match idx {
        1 => (182.0, 257.0),
        2 => (148.0, 210.0),
        3 => (297.0, 420.0),
        4 => (215.9, 279.4),
        5 => (102.0, 152.0),
        _ => (210.0, 297.0),
    };
    if landscape {
        (h, w)
    } else {
        (w, h)
    }
}

/// 把一张图片按「纸张 + 旋转 + 边距」合成打印页（白底，居中 contain）。
fn compose_print_page(
    img: &RgbaImage,
    page_w: u32,
    page_h: u32,
    rotate_deg: u32,
    margin_mm: f32,
) -> RgbaImage {
    use image::imageops;
    let rotated = match rotate_deg % 360 {
        90 => imageops::rotate90(img),
        180 => imageops::rotate180(img),
        270 => imageops::rotate270(img),
        _ => img.clone(),
    };
    let (rw, rh) = rotated.dimensions();
    let mut page = RgbaImage::from_pixel(page_w.max(1), page_h.max(1), image::Rgba([255, 255, 255, 255]));
    if rw == 0 || rh == 0 {
        return page;
    }
    let margin_px = if margin_mm > 0.0 {
        margin_mm / 25.4 * 300.0
    } else {
        0.0
    };
    let avail_w = (page_w as f32 - 2.0 * margin_px).max(1.0);
    let avail_h = (page_h as f32 - 2.0 * margin_px).max(1.0);
    let scale = (avail_w / rw as f32).min(avail_h / rh as f32);
    let tw = ((rw as f32 * scale).round() as u32).max(1).min(page_w.max(1));
    let th = ((rh as f32 * scale).round() as u32).max(1).min(page_h.max(1));
    let resized = imageops::resize(&rotated, tw, th, imageops::FilterType::Lanczos3);
    let x = ((page_w as i64 - tw as i64) / 2).max(0);
    let y = ((page_h as i64 - th as i64) / 2).max(0);
    imageops::overlay(&mut page, &resized, x, y);
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 自然排序按数字大小() {
        use std::cmp::Ordering;
        assert_eq!(natural_cmp("a2.jpg", "a10.jpg"), Ordering::Less);
        assert_eq!(natural_cmp("a10.jpg", "a2.jpg"), Ordering::Greater);
        assert_eq!(natural_cmp("a01.jpg", "a1.jpg"), Ordering::Greater);
    }

    #[test]
    fn 非法文件名与保留名判断() {
        assert!(invalid_stem(""));
        assert!(invalid_stem("a/b"));
        assert!(invalid_stem("CON"));
        assert!(invalid_stem("con"));
        assert!(invalid_stem("末尾."));
        assert!(!invalid_stem("正常名称-001"));
        assert!(!invalid_stem("console"));
    }

    #[test]
    fn 打印合成按纸张旋转并留白边() {
        let img = RgbaImage::from_pixel(400, 200, image::Rgba([255, 0, 0, 255]));
        let page = compose_print_page(&img, 600, 600, 90, 0.0);
        assert_eq!(page.dimensions(), (600, 600));
        // 旋转 90° 后为 200×400，页面 600×600 缩放后宽 300 高 600
        let mut min_x = 600u32;
        let mut max_x = 0u32;
        let mut min_y = 600u32;
        let mut max_y = 0u32;
        for (x, y, px) in page.enumerate_pixels() {
            if px[0] > 200 && px[1] < 50 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        assert!(min_x >= 150 && max_x <= 450, "x range {min_x}..{max_x}");
        assert!(max_y - min_y > max_x - min_x, "旋转后应竖长");
        // 留边 5mm 时内容宽度不超过 600 - 118
        let page2 = compose_print_page(&img, 600, 600, 0, 5.0);
        let count = page2.pixels().filter(|p| p[0] > 200 && p[1] < 50).count();
        assert!(count > 0);
        assert_eq!(print_paper_mm(0, false), (210.0, 297.0));
        assert_eq!(print_paper_mm(0, true), (297.0, 210.0));
    }

    #[test]
    fn 逐张旋转覆盖统一角度() {
        let mut view = BatchView::default();
        let a = PathBuf::from("a.jpg");
        let b = PathBuf::from("b.jpg");
        view.prn_rotate = 1; // 90°
        assert_eq!(view.prn_rotation(&a), 1);
        view.prn_rot_map.insert(a.clone(), 3);
        assert_eq!(view.prn_rotation(&a), 3);
        assert_eq!(view.prn_rotation(&b), 1);
        view.prn_rot_map.remove(&a);
        assert_eq!(view.prn_rotation(&a), 1);
    }
}
