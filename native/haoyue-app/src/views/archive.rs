//! 压缩工具：调用随包 7-Zip（`native/bin/7z.exe`）压缩 / 解压 / 分卷。
//!
//! 全程数组传参、不经 shell，避免路径中的空格与特殊字符被解释；
//! 进度从 `-bsp1` 的百分比输出解析，支持中途取消。

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::app::{Toast, ToastKind};
use crate::assets;
use crate::theme::{fs, radius, Palette};

pub const MODES: &[&str] = &["压缩", "解压"];

/// 7-Zip 运行状态。
struct Runner {
    child: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
    percent: Arc<AtomicU8>,
    log: Arc<Mutex<Vec<String>>>,
    done: Arc<AtomicBool>,
    ok: Arc<AtomicBool>,
}

impl Runner {
    fn spawn(args: Vec<String>) -> Result<Self, String> {
        let exe = assets::seven_zip().ok_or_else(|| "未找到 7z.exe，请重新安装程序".to_owned())?;
        let mut cmd = Command::new(&exe);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("启动 7-Zip 失败：{e}"))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let percent = Arc::new(AtomicU8::new(0));
        let log = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(AtomicBool::new(false));
        let ok = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let child_slot = Arc::new(Mutex::new(Some(child)));

        // 读取 stdout 进度（7-Zip -bsp1 用 \r 覆盖刷新百分比）
        if let Some(out) = stdout {
            let percent = percent.clone();
            let log = log.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(out);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            for seg in line.split(['\r', '\n']) {
                                let seg = seg.trim();
                                if seg.is_empty() {
                                    continue;
                                }
                                if let Some(idx) = seg.find('%') {
                                    let digits: String = seg[..idx]
                                        .chars()
                                        .rev()
                                        .take_while(|c| c.is_ascii_digit())
                                        .collect::<String>()
                                        .chars()
                                        .rev()
                                        .collect();
                                    if let Ok(v) = digits.parse::<u8>() {
                                        percent.store(v.min(100), Ordering::Relaxed);
                                    }
                                } else if let Ok(mut l) = log.lock() {
                                    if l.len() < 200 {
                                        l.push(seg.to_owned());
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
        if let Some(err) = stderr {
            let log = log.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(err);
                let mut line = String::new();
                while let Ok(n) = reader.read_line(&mut line) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut l) = log.lock() {
                        if l.len() < 200 {
                            l.push(line.trim().to_owned());
                        }
                    }
                    line.clear();
                }
            });
        }

        // 等待线程：置位 done / ok
        {
            let child_slot = child_slot.clone();
            let done = done.clone();
            let ok = ok.clone();
            std::thread::spawn(move || loop {
                let status = {
                    let mut guard = child_slot.lock().unwrap();
                    match guard.as_mut() {
                        Some(c) => c.try_wait().ok().flatten(),
                        None => Some(std::process::ExitStatus::default()),
                    }
                };
                match status {
                    Some(st) => {
                        ok.store(st.success(), Ordering::Relaxed);
                        done.store(true, Ordering::Relaxed);
                        break;
                    }
                    None => std::thread::sleep(std::time::Duration::from_millis(120)),
                }
            });
        }

        Ok(Self {
            child: child_slot,
            cancelled,
            percent,
            log,
            done,
            ok,
        })
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
    }
}

/// 压缩包内单个条目（`7z l -slt` 解析结果）。
#[derive(Clone)]
struct ArchiveEntry {
    path: String,
    size: u64,
    is_dir: bool,
    modified: String,
}

type ArchiveListRx = std::sync::mpsc::Receiver<Result<(String, Vec<ArchiveEntry>), String>>;

pub struct ArchiveView {
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    pub tab: usize,
    /// 压缩源（文件或文件夹）。
    sources: Vec<PathBuf>,
    /// 输出压缩包路径（手动模式由用户指定，自动模式实时计算）。
    output: String,
    /// 压缩到：0 手动选择位置，1 源文件所在目录，2 桌面。
    out_mode: usize,
    format: usize,
    level: u8,
    password: String,
    /// 加密文件名（仅 7z 且设置了密码时生效）。
    encrypt_names: bool,
    volume_mb: u32,
    /// 解压源（可多选）。
    archives: Vec<PathBuf>,
    /// 解压到：0 同名子文件夹，1 压缩包所在目录，2 桌面同名文件夹，3 指定目录。
    ex_mode: usize,
    out_dir: String,
    overwrite: bool,
    /// 多压缩包逐个解压的待执行队列（每个元素是一组 7z 参数）。
    extract_queue: Vec<Vec<String>>,
    extract_total: usize,
    extract_index: usize,
    /// 压缩包内容浏览。
    list_entries: Option<Vec<ArchiveEntry>>,
    list_title: String,
    list_loading: bool,
    list_rx: Option<ArchiveListRx>,
    runner: Option<Runner>,
    progress: u8,
    last: String,
    /// 压缩包图标关联状态缓存（首次渲染时查询一次）。
    icon_states: Option<Vec<(&'static str, crate::archive_icons::IconState)>>,
    icon_note: String,
}

impl Default for ArchiveView {
    fn default() -> Self {
        Self {
            tab: 0,
            pane_width: 340.0,
            sources: Vec::new(),
            output: String::new(),
            out_mode: 0,
            format: 0,
            level: 5,
            password: String::new(),
            encrypt_names: true,
            volume_mb: 0,
            archives: Vec::new(),
            ex_mode: 0,
            out_dir: String::new(),
            overwrite: true,
            extract_queue: Vec::new(),
            extract_total: 0,
            extract_index: 0,
            list_entries: None,
            list_title: String::new(),
            list_loading: false,
            list_rx: None,
            runner: None,
            progress: 0,
            last: String::new(),
            icon_states: None,
            icon_note: String::new(),
        }
    }
}

impl ArchiveView {
    /// 接收窗口拖放：压缩页加入待压缩源，解压页加入压缩包列表。
    pub fn handle_dropped(&mut self, paths: &[PathBuf]) -> Option<String> {
        let mut added = 0usize;
        let mut skipped = 0usize;
        if self.tab == 0 {
            for p in paths {
                if p.exists() && !self.sources.iter().any(|s| s == p) {
                    self.sources.push(p.clone());
                    added += 1;
                }
            }
            if added > 0 {
                return Some(format!("已加入 {added} 个待压缩项"));
            }
        } else {
            for p in paths {
                if p.is_file() && is_archive_path(p) {
                    if !self.archives.iter().any(|a| a == p) {
                        self.archives.push(p.clone());
                        added += 1;
                    }
                } else {
                    skipped += 1;
                }
            }
            if added > 0 {
                return Some(if skipped > 0 {
                    format!("已加入 {added} 个压缩包（忽略 {skipped} 个非压缩包）")
                } else {
                    format!("已加入 {added} 个压缩包")
                });
            }
            if skipped > 0 {
                return Some("拖入的文件不是支持的压缩包".to_owned());
            }
        }
        None
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        self.poll();
        self.poll_list();
        super::panel(ui, p, |ui| {
            super::page_header(ui, p, "压缩工具", "7z / ZIP 压缩与 16 种格式解压");
            super::subnav(ui, p, MODES, &mut self.tab);
            super::divider(ui, p);
            ui.horizontal_top(|ui| {
                super::pane(ui, p, self.pane_width, |ui| {
                    if self.tab == 0 {
                        self.ui_compress(ui, p, toast, ctx);
                    } else {
                        self.ui_extract(ui, p, toast, ctx);
                    }
                });
                super::pane_handle(ui, p, &mut self.pane_width);
                super::work(ui, p, |ui| {
                    self.ui_icons(ui, p, toast, ctx);
                    super::divider(ui, p);
                    self.ui_status(ui, p, ctx);
                });
            });
        });
        self.ui_list_dialog(ctx, p);
    }

    fn poll_list(&mut self) {
        let Some(rx) = &self.list_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok((title, entries))) => {
                self.list_title = title;
                self.list_entries = Some(entries);
                self.list_loading = false;
                self.list_rx = None;
            }
            Ok(Err(e)) => {
                self.list_title = format!("读取失败：{e}");
                self.list_entries = Some(Vec::new());
                self.list_loading = false;
                self.list_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.list_loading = true;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.list_title = "读取失败：线程异常退出".to_owned();
                self.list_entries = Some(Vec::new());
                self.list_loading = false;
                self.list_rx = None;
            }
        }
    }

    /// 压缩包内容浏览对话框（独立表格：路径 / 大小 / 修改时间）。
    fn ui_list_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.list_loading && self.list_entries.is_none() {
            return;
        }
        let mut open = true;
        let title = format!("压缩包内容 · {}", self.list_title);
        egui::Window::new(title)
            .collapsible(false)
            .resizable(true)
            .default_width(640.0)
            .default_height(420.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .open(&mut open)
            .show(ctx, |ui| {
                if self.list_loading && self.list_entries.is_none() {
                    super::busy_row(ui, p, "正在读取压缩包内容…");
                    return;
                }
                let entries = self.list_entries.clone().unwrap_or_default();
                if entries.is_empty() {
                    super::hint(ui, p, "没有内容或读取失败。");
                    return;
                }
                let dirs = entries.iter().filter(|e| e.is_dir).count();
                let files = entries.len() - dirs;
                super::hint(
                    ui,
                    p,
                    &format!(
                        "共 {} 项（{} 个文件，{} 个文件夹）",
                        entries.len(),
                        files,
                        dirs
                    ),
                );
                ui.add_space(4.0);
                let h = (ui.available_height() - 8.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        super::table(
                            ui,
                            p,
                            &["路径", "大小", "修改时间"],
                            entries.len(),
                            |ui, i| {
                                let e = &entries[i];
                                let name = if e.is_dir {
                                    format!("{}/", e.path)
                                } else {
                                    e.path.clone()
                                };
                                super::cell(ui, p, super::elide(&name, 52));
                                let size = if e.is_dir {
                                    "—".to_owned()
                                } else {
                                    fmt_bytes(e.size)
                                };
                                super::cell_dim(ui, p, size);
                                super::cell_dim(ui, p, super::elide(&e.modified, 23));
                            },
                        );
                    });
            });
        if !open {
            self.list_entries = None;
            self.list_loading = false;
            self.list_rx = None;
        }
    }

    /// 右侧：任务状态 + 7-Zip 输出。
    fn ui_status(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        let busy = self.busy();
        ui.horizontal(|ui| {
            super::section_title(ui, p, "任务状态");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, color) = if busy {
                    ("进行中", p.accent)
                } else if self.last.starts_with("失败") {
                    ("失败", p.danger)
                } else if self.last.starts_with("完成") {
                    ("已完成", p.green)
                } else {
                    ("空闲", p.text_dim)
                };
                super::chip(ui, p, text, color);
            });
        });
        if busy {
            super::progress(
                ui,
                p,
                self.progress as f32 / 100.0,
                &format!("正在处理… {}%", self.progress),
            );
            if super::icon_button(ui, p, "取消").clicked() {
                if let Some(r) = &self.runner {
                    r.cancel();
                }
                self.extract_queue.clear();
                self.last = "已取消".to_owned();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        } else if self.last.is_empty() {
            super::hint(
                ui,
                p,
                "填写左侧参数后开始压缩或解压，这里会显示 7-Zip 的实时输出。",
            );
        } else {
            ui.label(egui::RichText::new(&self.last).size(fs::BODY).color(p.text));
        }
        ui.add_space(6.0);
        super::divider(ui, p);
        ui.label(
            egui::RichText::new("7-Zip 输出")
                .size(fs::LABEL)
                .strong()
                .color(p.text),
        );
        ui.add_space(4.0);
        let h = (ui.available_height() - 8.0).max(120.0);
        egui::Frame::new()
            .fill(p.canvas)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(egui::CornerRadius::same(radius::SM))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_height(h - 22.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let log = self
                            .runner
                            .as_ref()
                            .and_then(|r| r.log.lock().ok().map(|l| l.clone()))
                            .unwrap_or_default();
                        if log.is_empty() {
                            super::hint(ui, p, "（暂无输出）");
                        }
                        for line in log {
                            super::mono(ui, p, &line);
                        }
                    });
            });
    }

    /// 压缩包图标关联（.7z/.zip 指向随包的 archive.ico）。
    fn ui_icons(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        if self.icon_states.is_none() {
            self.icon_states = Some(crate::archive_icons::states());
        }
        let any_ours = self
            .icon_states
            .as_ref()
            .map(|states| {
                states
                    .iter()
                    .any(|(_, st)| *st == crate::archive_icons::IconState::Ours)
            })
            .unwrap_or(false);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("文件关联")
                    .size(fs::LABEL)
                    .strong()
                    .color(p.text),
            );
            if let Some(states) = &self.icon_states {
                for (ext, state) in states {
                    let ours = *state == crate::archive_icons::IconState::Ours;
                    super::chip(
                        ui,
                        p,
                        &format!(".{ext} {}", state.label()),
                        if ours { p.green } else { p.text_dim },
                    );
                }
            }
            if super::icon_button(ui, p, "关联图标").clicked() {
                match crate::archive_icons::apply() {
                    Ok(msg) => {
                        self.icon_note = msg;
                        self.icon_states = Some(crate::archive_icons::states());
                        toast.show(ctx, ToastKind::Ok, "图标关联已更新");
                    }
                    Err(e) => toast.show(ctx, ToastKind::Err, e),
                }
            }
            if any_ours && super::icon_button(ui, p, "恢复默认").clicked() {
                match crate::archive_icons::restore() {
                    Ok(msg) => {
                        self.icon_note = msg;
                        self.icon_states = Some(crate::archive_icons::states());
                        toast.show(ctx, ToastKind::Ok, "已恢复默认图标");
                    }
                    Err(e) => toast.show(ctx, ToastKind::Err, e),
                }
            }
            if !self.icon_note.is_empty() {
                super::hint(ui, p, &self.icon_note);
            }
        });
    }

    fn ui_compress(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        self.refresh_auto_output();
        super::section_title(ui, p, "压缩设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "添加文件…").clicked() {
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    self.sources.extend(files);
                }
            }
            if super::icon_button(ui, p, "添加文件夹…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.sources.push(dir);
                }
            }
            if super::icon_button(ui, p, "清空").clicked() {
                self.sources.clear();
                if self.out_mode == 0 {
                    self.output.clear();
                }
            }
        });
        self.refresh_auto_output();
        if self.sources.is_empty() {
            super::hint(ui, p, "尚未添加要压缩的文件或文件夹");
        } else {
            egui::ScrollArea::vertical()
                .max_height(96.0)
                .show(ui, |ui| {
                    for src in &self.sources {
                        super::mono(ui, p, &src.display().to_string());
                    }
                });
            super::hint(ui, p, &format!("共 {} 项", self.sources.len()));
        }
        super::divider(ui, p);
        super::form_row(ui, p, "压缩到", |ui| {
            egui::ComboBox::from_id_salt("arc-out-mode")
                .width(150.0)
                .selected_text(
                    ["每次选择位置（手动）", "源文件所在目录", "桌面"][self.out_mode.min(2)],
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.out_mode, 0, "每次选择位置（手动）");
                    ui.selectable_value(&mut self.out_mode, 1, "源文件所在目录（自动命名）");
                    ui.selectable_value(&mut self.out_mode, 2, "桌面（自动命名）");
                });
        });
        super::form_row(ui, p, "格式", |ui| {
            egui::ComboBox::from_id_salt("arc-fmt")
                .width(150.0)
                .selected_text(if self.format == 0 {
                    "7z（体积最小）"
                } else {
                    "zip（兼容性最好）"
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.format, 0, "7z（体积最小）");
                    ui.selectable_value(&mut self.format, 1, "zip（兼容性最好）");
                });
        });
        super::form_row(ui, p, "压缩等级", |ui| {
            let label = match self.level {
                0 => "仅存储（不压缩）",
                1..=3 => "快速（体积较大）",
                4..=6 => "标准（推荐）",
                _ => "最大（速度较慢）",
            };
            egui::ComboBox::from_id_salt("arc-level")
                .width(150.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.level, 1, "快速（体积较大）");
                    ui.selectable_value(&mut self.level, 5, "标准（推荐）");
                    ui.selectable_value(&mut self.level, 9, "最大（速度较慢）");
                    ui.selectable_value(&mut self.level, 0, "仅存储（不压缩）");
                });
        });
        super::slider_row(ui, p, "等级数值", |ui| {
            ui.add(egui::Slider::new(&mut self.level, 0..=9));
        });
        super::form_row(ui, p, "密码", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.password)
                    .desired_width(150.0)
                    .hint_text("留空不加密")
                    .password(true),
            );
        });
        if self.format == 0 {
            ui.checkbox(&mut self.encrypt_names, "加密文件名（仅 7z）");
            super::form_row(ui, p, "分卷", |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.volume_mb)
                        .range(0..=2048)
                        .suffix(" MB"),
                );
            });
            super::hint(ui, p, "加密文件名需同时设置密码；分卷填 0 表示不分割");
        } else {
            super::hint(
                ui,
                p,
                "ZIP 仅加密内容（文件名可见），不支持分卷与加密文件名",
            );
        }
        super::form_row(ui, p, "输出到", |ui| {
            if self.out_mode == 0 {
                ui.add(egui::TextEdit::singleline(&mut self.output).desired_width(120.0));
                if super::icon_button(ui, p, "浏览…").clicked() {
                    let ext = if self.format == 0 { "7z" } else { "zip" };
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("压缩包.{ext}"))
                        .save_file()
                    {
                        self.output = path.display().to_string();
                    }
                }
            } else if self.output.is_empty() {
                super::hint(ui, p, "添加内容后自动命名");
            } else {
                ui.label(
                    egui::RichText::new(super::elide(&self.output, 28))
                        .size(fs::SMALL)
                        .color(p.text_dim),
                );
            }
        });
        ui.add_space(6.0);
        let can = !self.sources.is_empty()
            && (self.out_mode != 0 || !self.output.is_empty())
            && !self.busy();
        if super::primary_button_enabled(ui, p, can, "开始压缩").clicked() {
            self.start_compress(toast, ctx);
        }
    }

    /// 自动模式（源目录 / 桌面）下实时计算压缩包输出路径，遇到同名文件追加 _1/_2。
    fn refresh_auto_output(&mut self) {
        if self.out_mode == 0 {
            return;
        }
        let ext = if self.format == 0 { "7z" } else { "zip" };
        let name = match self.sources.first() {
            Some(first) => {
                let stem = first
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "压缩包".to_owned());
                format!("{stem}.{ext}")
            }
            None => return,
        };
        let dir = if self.out_mode == 2 {
            desktop_dir()
        } else {
            match self.sources.first().and_then(|f| f.parent()) {
                Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
                _ => return,
            }
        };
        let out = unique_output(dir.join(name));
        self.output = out.display().to_string();
    }

    fn ui_extract(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        super::section_title(ui, p, "解压设置");
        super::toolbar(ui, |ui| {
            if super::icon_button(ui, p, "选择压缩包…").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter(
                        "压缩包",
                        &["7z", "zip", "rar", "tar", "gz", "bz2", "xz", "cab", "iso"],
                    )
                    .pick_files()
                {
                    self.archives = files;
                    self.last.clear();
                }
            }
            if super::icon_button(ui, p, "清空").clicked() {
                self.archives.clear();
                self.last.clear();
            }
        });
        if self.archives.is_empty() {
            super::hint(ui, p, "尚未选择压缩包");
        } else {
            super::hint(
                ui,
                p,
                &format!("已选择 {} 个压缩包，逐个自动解压", self.archives.len()),
            );
            egui::ScrollArea::vertical()
                .max_height(96.0)
                .show(ui, |ui| {
                    for a in &self.archives {
                        let name = a
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| a.display().to_string());
                        super::mono(ui, p, &super::elide(&name, 36));
                    }
                });
        }
        super::divider(ui, p);
        super::form_row(ui, p, "解压到", |ui| {
            egui::ComboBox::from_id_salt("arc-ex-mode")
                .width(150.0)
                .selected_text(
                    [
                        "同名子文件夹（推荐）",
                        "压缩包所在目录",
                        "桌面同名文件夹",
                        "指定目录…",
                    ][self.ex_mode.min(3)],
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.ex_mode, 0, "同名子文件夹（推荐）");
                    ui.selectable_value(&mut self.ex_mode, 1, "压缩包所在目录");
                    ui.selectable_value(&mut self.ex_mode, 2, "桌面同名文件夹");
                    ui.selectable_value(&mut self.ex_mode, 3, "指定目录…");
                });
        });
        if self.ex_mode == 3 {
            super::form_row(ui, p, "目标目录", |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.out_dir).desired_width(110.0));
                if super::icon_button(ui, p, "浏览…").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.out_dir = dir.display().to_string();
                    }
                }
            });
        } else if let Some(first) = self.archives.first() {
            let target = extract_target(first, self.ex_mode, &self.out_dir);
            super::hint(ui, p, &format!("首个压缩包将解压到：{}", target.display()));
        }
        if ui.checkbox(&mut self.overwrite, "覆盖同名文件").changed() {
            self.last.clear();
        }
        super::divider(ui, p);
        let can = !self.archives.is_empty()
            && !self.busy()
            && (self.ex_mode != 3 || !self.out_dir.is_empty());
        if super::primary_button_enabled(ui, p, can, "开始解压").clicked() {
            self.start_extract(toast, ctx);
        }
        if super::icon_button_enabled(
            ui,
            p,
            !self.archives.is_empty() && !self.busy(),
            "查看压缩包内容",
        )
        .clicked()
        {
            self.start_list(toast, ctx);
        }
    }

    fn busy(&self) -> bool {
        self.runner
            .as_ref()
            .map(|r| !r.done.load(Ordering::Relaxed))
            .unwrap_or(false)
    }

    fn start_compress(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let out = PathBuf::from(&self.output);
        let mut args = vec!["a".to_owned(), "-y".to_owned(), "-bsp1".to_owned()];
        if self.format == 0 {
            args.push("-t7z".to_owned());
            args.push(format!("-mx={}", self.level));
        } else {
            args.push("-tzip".to_owned());
            args.push(format!("-mx={}", self.level.min(9)));
        }
        if !self.password.is_empty() {
            args.push(format!("-p{}", self.password));
            // 仅 7z 支持加密文件名（-mhe）；ZIP 格式传 -mhe 会被 7-Zip 直接判错（exit 2）
            if self.format == 0 && self.encrypt_names {
                args.push("-mhe=on".to_owned());
            }
        }
        if self.format == 0 && self.volume_mb > 0 {
            args.push(format!("-v{}m", self.volume_mb));
        }
        args.push(out.display().to_string());
        for src in &self.sources {
            // 文件夹加 -r 递归；通配符形式让 7z 只收录内容而非绝对路径
            let path = if src.is_dir() {
                args.push("-r".to_owned());
                format!("{}\\*", src.display())
            } else {
                src.display().to_string()
            };
            args.push(path);
        }
        self.extract_total = 0;
        match Runner::spawn(args) {
            Ok(r) => {
                self.progress = 0;
                self.last = "正在压缩…".to_owned();
                self.runner = Some(r);
                crate::diag::log("archive", &format!("压缩 → {}", out.display()));
            }
            Err(e) => toast.show(ctx, ToastKind::Err, e),
        }
    }

    fn start_extract(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        if self.archives.is_empty() {
            return;
        }
        let mut jobs: Vec<Vec<String>> = Vec::new();
        for arc in &self.archives {
            let out = extract_target(arc, self.ex_mode, &self.out_dir);
            let mut args = vec!["x".to_owned(), "-bsp1".to_owned()];
            if self.overwrite {
                // 覆盖同名文件
                args.push("-y".to_owned());
            } else {
                // 不覆盖：跳过已存在的文件。不给 -y 也没给 -aos 时 7-Zip 会转交互式询问，
                // stdin 为 null 收到 EOF 直接以 exit 255 中断整次解压
                args.push("-aos".to_owned());
            }
            if !self.password.is_empty() {
                args.push(format!("-p{}", self.password));
            }
            args.push(arc.display().to_string());
            args.push(format!("-o{}", out.display()));
            jobs.push(args);
        }
        self.extract_total = jobs.len();
        self.extract_index = 0;
        self.extract_queue = jobs;
        self.run_next_extract();
        if self.runner.is_none() && self.last.starts_with("失败") {
            toast.show(ctx, ToastKind::Err, self.last.clone());
        }
    }

    /// 从解压队列取出下一个压缩包启动 7-Zip。
    fn run_next_extract(&mut self) {
        let Some(args) = self.extract_queue.first().cloned() else {
            return;
        };
        self.extract_queue.remove(0);
        match Runner::spawn(args) {
            Ok(r) => {
                self.progress = 0;
                self.extract_index += 1;
                self.last = if self.extract_total > 1 {
                    format!("正在解压（{}/{}）…", self.extract_index, self.extract_total)
                } else {
                    "正在解压…".to_owned()
                };
                self.runner = Some(r);
            }
            Err(e) => {
                self.extract_queue.clear();
                self.last = format!("失败：{e}");
            }
        }
    }

    fn start_list(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(arc) = self.archives.first().cloned() else {
            toast.show(ctx, ToastKind::Err, "请先选择压缩包");
            return;
        };
        let password = self.password.clone();
        self.list_loading = true;
        self.list_entries = None;
        self.list_title = arc
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(list_archive_entries(&arc, &password));
        });
        self.list_rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    fn poll(&mut self) {
        let (pct, done, ok, cancelled) = match &self.runner {
            Some(r) => (
                r.percent.load(Ordering::Relaxed),
                r.done.load(Ordering::Relaxed),
                r.ok.load(Ordering::Relaxed),
                r.cancelled.load(Ordering::Relaxed),
            ),
            None => return,
        };
        self.progress = pct;
        if !done {
            return;
        }
        if cancelled {
            self.extract_queue.clear();
            self.last = "已取消".to_owned();
            return;
        }
        if !ok {
            self.extract_queue.clear();
            self.last = "失败：详见输出".to_owned();
            return;
        }
        if !self.extract_queue.is_empty() {
            self.run_next_extract();
            return;
        }
        self.last = if self.extract_total > 1 {
            format!("完成（共 {} 个压缩包）", self.extract_total)
        } else {
            "完成".to_owned()
        };
    }
}

/// 常见压缩包扩展名判断（拖放路由用）。
fn is_archive_path(path: &std::path::Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "7z" | "zip"
            | "rar"
            | "tar"
            | "gz"
            | "tgz"
            | "bz2"
            | "tbz2"
            | "xz"
            | "txz"
            | "lzma"
            | "zst"
            | "cab"
            | "iso"
            | "wim"
            | "arj"
            | "lzh"
            | "001"
    )
}

fn desktop_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let d = PathBuf::from(profile).join("Desktop");
        if d.is_dir() {
            return d;
        }
    }
    std::env::temp_dir()
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// 按「解压到」模式计算某个压缩包的目标目录。
fn extract_target(arc: &std::path::Path, mode: usize, manual: &str) -> PathBuf {
    let stem = arc
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "解压结果".to_owned());
    let parent = arc
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    match mode {
        0 => parent.join(stem),
        1 => parent,
        2 => desktop_dir().join(stem),
        _ => PathBuf::from(manual),
    }
}

/// 自动命名遇到同名文件时追加 _1/_2，避免覆盖已有压缩包或源文件。
fn unique_output(base: PathBuf) -> PathBuf {
    if !base.exists() {
        return base;
    }
    let stem = base
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = base
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parent = base.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    for i in 1..=99 {
        let name = if ext.is_empty() {
            format!("{stem}_{i}")
        } else {
            format!("{stem}_{i}.{ext}")
        };
        let cand = parent.join(name);
        if !cand.exists() {
            return cand;
        }
    }
    base
}

/// 读取压缩包条目列表（`7z l -slt -sccUTF-8`）。
fn list_archive_entries(
    arc: &std::path::Path,
    password: &str,
) -> Result<(String, Vec<ArchiveEntry>), String> {
    let exe = assets::seven_zip().ok_or_else(|| "未找到 7z.exe，请重新安装程序".to_owned())?;
    let mut cmd = Command::new(&exe);
    cmd.args(["l", "-slt", "-sccUTF-8"]);
    if !password.is_empty() {
        cmd.arg(format!("-p{password}"));
    }
    cmd.arg(arc);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("启动 7-Zip 失败：{e}"))?;
    let title = arc
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let out = String::from_utf8_lossy(&output.stdout);
        let tail = out
            .lines()
            .rev()
            .find(|l| {
                let t = l.trim();
                !t.is_empty()
                    && (t.contains("ERROR") || t.contains("错误") || t.contains("Wrong password"))
            })
            .map(|l| l.trim().to_owned())
            .unwrap_or_default();
        let msg = if !err.is_empty() {
            err
        } else if !tail.is_empty() {
            tail
        } else {
            "读取列表失败（可能密码错误或格式不支持）".to_owned()
        };
        return Err(msg);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok((title, parse_slt(&text)))
}

/// 解析 `7z l -slt` 输出（`----------` 之后按空行分块，每块 Key = Value）。
fn parse_slt(text: &str) -> Vec<ArchiveEntry> {
    let mut entries = Vec::new();
    let mut in_entries = false;
    let mut cur: Vec<(String, String)> = Vec::new();
    fn flush(cur: &mut Vec<(String, String)>, entries: &mut Vec<ArchiveEntry>) {
        if cur.is_empty() {
            return;
        }
        let get = |key: &str| cur.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        if let Some(path) = get("Path") {
            if !path.is_empty() {
                let is_dir = get("Folder").map(|v| v == "+").unwrap_or(false);
                let size = get("Size").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                let modified = get("Modified").unwrap_or_default();
                entries.push(ArchiveEntry {
                    path,
                    size,
                    is_dir,
                    modified,
                });
            }
        }
        cur.clear();
    }
    for line in text.lines() {
        if line.starts_with("----------") {
            in_entries = true;
            cur.clear();
            continue;
        }
        if !in_entries {
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut cur, &mut entries);
            continue;
        }
        if let Some((k, v)) = line.split_once(" = ") {
            cur.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    flush(&mut cur, &mut entries);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析slt列表() {
        let sample = "7-Zip 26.03\n\nListing archive: a.zip\n\n--\nPath = a.zip\nType = zip\n\n----------\nPath = dir/\nFolder = +\nSize = 0\nModified = 2026-01-02 03:04:05\n\nPath = dir/a.txt\nFolder = -\nSize = 12\nModified = 2026-01-02 03:04:05\n\n";
        let entries = parse_slt(sample);
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_dir);
        assert_eq!(entries[1].path, "dir/a.txt");
        assert_eq!(entries[1].size, 12);
    }

    #[test]
    fn 解压目标按模式计算() {
        let arc = std::path::Path::new("E:\\tmp\\a\\pack.tar.gz");
        assert!(extract_target(arc, 0, "").ends_with("pack.tar"));
        assert_eq!(
            extract_target(arc, 1, ""),
            std::path::Path::new("E:\\tmp\\a")
        );
        assert_eq!(
            extract_target(arc, 3, "D:\\out"),
            std::path::Path::new("D:\\out")
        );
    }
}
