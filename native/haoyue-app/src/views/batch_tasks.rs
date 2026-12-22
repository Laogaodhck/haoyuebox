//! 批量工具任务与画布实现：重命名、去水印、转换、压缩、打印预览画布。

use super::*;

impl BatchView {
    pub(super) fn run_rename(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
        let total = pairs.len();
        self.job = Some(Job::spawn_ctx("批量重命名", now, total, move |ctx| {
            let mut done = 0usize;
            let mut skipped = skipped_pre;
            // 先重命名到临时名，避免 A→B 与 B→C 目标冲突
            let mut temp: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::new();
            for (i, (src, dst)) in pairs.iter().enumerate() {
                if ctx.cancelled() {
                    for (tmp, _, back) in &temp {
                        let _ = std::fs::rename(tmp, back);
                    }
                    return Ok(format!("已取消：未修改文件（已恢复 {} 项）", temp.len()));
                }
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
                    ctx.inc();
                    continue;
                }
                match std::fs::rename(&tmp, &dst) {
                    Ok(()) => done += 1,
                    Err(_) => {
                        let _ = std::fs::rename(&tmp, &src);
                        skipped += 1;
                    }
                }
                ctx.inc();
            }
            Ok(format!("已重命名 {done} 个文件，跳过 {skipped} 个"))
        }));
        let _ = toast;
        let _ = ctx;
    }
    pub(super) fn run_dewatermark(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
        let now = now_secs();
        let total = files.len();
        self.job = Some(Job::spawn_ctx("批量去水印", now, total, move |ctx| {
            let work = |path: &PathBuf| -> bool {
                let Ok(img) = encode::load(path) else {
                    return false;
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
                encode::save(&target, &out, fmt, 92, 300, [255, 255, 255]).is_ok()
            };
            let (results, cancelled) = parallel_chunks(&files, &ctx, work);
            let done = results.into_iter().filter(|ok| *ok).count();
            if cancelled {
                Ok(format!("已取消：已处理 {done} 张图片"))
            } else {
                Ok(format!("已处理 {done} 张图片"))
            }
        }));
    }
    pub(super) fn run_convert(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
        let total = files.len();
        self.job = Some(Job::spawn_ctx("格式转换", now, total, move |ctx| {
            if merge {
                let mut done = 0usize;
                let mut pages = Vec::new();
                let mut cancelled = false;
                for path in &files {
                    if ctx.cancelled() {
                        cancelled = true;
                        break;
                    }
                    if let Ok(img) = encode::load(path) {
                        pages.push(img);
                        done += 1;
                    }
                    ctx.inc();
                }
                if cancelled {
                    return Ok(format!("已取消：已读取 {done} 张图片，未生成 PDF"));
                }
                if pages.is_empty() {
                    return Err("没有可转换的图片".to_owned());
                }
                let bytes = crate::pdf::images_to_pdf(&pages, 300.0)?;
                let target = out_dir.join("合并输出.pdf");
                std::fs::write(&target, bytes).map_err(|e| format!("写入 PDF 失败：{e}"))?;
                return Ok(format!("已转换 {done} 张图片"));
            }
            let work = |path: &PathBuf| -> bool {
                let Ok(img) = encode::load(path) else {
                    return false;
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
                let target = out_dir.join(format!("{stem}.{ext}"));
                let format = match ext {
                    "png" => Format::Png,
                    "webp" => Format::WebP,
                    _ => Format::Jpeg,
                };
                encode::save(&target, &img, format, quality, 300, bg).is_ok()
            };
            let (results, cancelled) = parallel_chunks(&files, &ctx, work);
            let done = results.into_iter().filter(|ok| *ok).count();
            if cancelled {
                Ok(format!("已取消：已转换 {done} 张图片"))
            } else {
                Ok(format!("已转换 {done} 张图片"))
            }
        }));
    }
    pub(super) fn run_optimize(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let files = self.source_files();
        if files.is_empty() {
            toast.show(ctx, ToastKind::Err, "所选文件夹没有图片");
            return;
        }
        let out_dir = PathBuf::from(&self.out_dir);
        let quality = self.cmp_quality;
        let edge = self.cmp_edge;
        let target_mode = self.cmp_mode == 1;
        let target_bytes = (self.cmp_target_kb.max(1) as u64) * 1024;
        let now = now_secs();
        let total = files.len();
        self.job = Some(Job::spawn_ctx("压缩优化", now, total, move |ctx| {
            std::fs::create_dir_all(&out_dir).map_err(|e| format!("创建输出目录失败：{e}"))?;
            let work = |path: &PathBuf| -> (u64, u64, bool) {
                let before = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                let Ok(img) = encode::load(path) else {
                    return (before, 0, false);
                };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "image".to_owned());
                let target = out_dir.join(format!("{stem}.jpg"));
                let bytes = if target_mode {
                    match encode::encode_to_target(
                        &img,
                        Format::Jpeg,
                        target_bytes,
                        300,
                        [255, 255, 255],
                        edge,
                    ) {
                        Ok(o) => o.bytes,
                        Err(_) => return (before, 0, false),
                    }
                } else {
                    let img = if edge > 0 {
                        encode::limit_edge(&img, edge)
                    } else {
                        img
                    };
                    match encode::encode(&img, Format::Jpeg, quality, 300, [255, 255, 255]) {
                        Ok(b) => b,
                        Err(_) => return (before, 0, false),
                    }
                };
                if std::fs::write(&target, &bytes).is_ok() {
                    (before, bytes.len() as u64, true)
                } else {
                    (before, 0, false)
                }
            };
            let (results, cancelled) = parallel_chunks(&files, &ctx, work);
            let mut done = 0;
            let mut before_total = 0u64;
            let mut after_total = 0u64;
            for (before, after, ok) in results {
                before_total += before;
                if ok {
                    after_total += after;
                    done += 1;
                }
            }
            let prefix = if cancelled { "已取消：" } else { "" };
            Ok(format!(
                "{prefix}已压缩 {done} 张：{:.1} MB → {:.1} MB",
                before_total as f64 / 1048576.0,
                after_total as f64 / 1048576.0
            ))
        }));
    }
    pub(super) fn ui_stage(&mut self, ui: &mut egui::Ui, p: &Palette) {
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
            crate::views::section_title(ui, p, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::views::chip(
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
                        crate::views::empty_state(ui, p, "暂无重命名预览", "先在左侧选择文件夹");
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
                    let preview_paths: Vec<PathBuf> =
                        self.preview.iter().map(|(src, _)| src.clone()).collect();
                    crate::views::table(
                        ui,
                        p,
                        &["缩略图", "序号", "原文件名", "新文件名（可编辑）", "状态"],
                        snapshot.len(),
                        |ui, i| {
                            let (old, custom, _new_name, status) = &snapshot[i];
                            let tex = self.thumbs.get_at(ui.ctx(), &preview_paths[i], i);
                            crate::views::thumb_cell(ui, p, tex);
                            crate::views::cell_dim(ui, p, format!("{:02}", i + 1));
                            crate::views::cell_dim(ui, p, crate::views::elide(old, 26));
                            let mut txt = custom.clone();
                            let ext = old
                                .rsplit_once('.')
                                .map(|(_, e)| format!(".{e}"))
                                .unwrap_or_default();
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
                        crate::views::empty_state(
                            ui,
                            p,
                            "尚未选择图片",
                            "先选择文件夹或图片，再执行批处理",
                        );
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
                    crate::views::table(
                        ui,
                        p,
                        &["缩略图", "序号", "文件名", "旋转", "操作"],
                        rows.len(),
                        |ui, i| {
                            let (name, rot, overridden) = &rows[i];
                            let tex = self.thumbs.get_at(ui.ctx(), &files[i], i);
                            crate::views::thumb_cell(ui, p, tex);
                            crate::views::cell_dim(ui, p, format!("{:02}", i + 1));
                            crate::views::cell(ui, p, crate::views::elide(name, 36));
                            ui.label(
                                egui::RichText::new(format!("{}°", rot * 90))
                                    .size(crate::theme::fs::SMALL)
                                    .color(if *overridden { p.accent } else { p.text_dim }),
                            );
                            ui.horizontal(|ui| {
                                if crate::views::icon_button(ui, p, "旋转 90°").clicked() {
                                    action = Some((i, (rot + 1) % 4));
                                }
                                if *overridden && crate::views::icon_button(ui, p, "重置").clicked()
                                {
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
                        crate::views::empty_state(
                            ui,
                            p,
                            "尚未选择图片",
                            "先选择文件夹或图片，再执行批处理",
                        );
                        return;
                    }
                    crate::views::table(
                        ui,
                        p,
                        &["缩略图", "序号", "文件名"],
                        files.len(),
                        |ui, i| {
                            let tex = self.thumbs.get_at(ui.ctx(), &files[i], i);
                            crate::views::thumb_cell(ui, p, tex);
                            crate::views::cell_dim(ui, p, format!("{:02}", i + 1));
                            crate::views::cell(
                                ui,
                                p,
                                crate::views::elide(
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
    pub(super) fn dw_stage(&mut self, ui: &mut egui::Ui, p: &Palette) {
        use haoyue_core::dewatermark::{NormRect, Stroke};

        let ctx = ui.ctx().clone();
        self.ensure_dw_preview(&ctx);
        crate::views::hint(
            ui,
            p,
            match self.dw_tool {
                0 => "在预览图上拖拽框选水印区域",
                1 => "按住左键涂抹水印区域",
                _ => "按住左键擦掉多余的涂抹",
            },
        );
        let Some(tex) = self.dw_tex.clone() else {
            crate::views::empty_state(
                ui,
                p,
                "先选择图片或文件夹",
                "选择后可在预览图上框选或涂抹水印",
            );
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
            let radius = self.dw_brush / 200.0; // 滑块为直径百分比
            let down = resp.is_pointer_button_down_on() || resp.dragged() || resp.drag_started();
            let primary_down = ui.ctx().input(|i| i.pointer.primary_down());
            let pos = resp
                .interact_pointer_pos()
                .or_else(|| ui.ctx().pointer_hover_pos());
            // 已在绘制且按键仍按下时继续（允许拖出图像边界，坐标会被钳制）
            if let Some(pos) = pos.filter(|_| down || (self.dw_stroke.is_some() && primary_down)) {
                let (x, y) = norm(pos);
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
                egui::pos2(
                    rect.left() + r.x * rect.width(),
                    rect.top() + r.y * rect.height(),
                ),
                egui::vec2(r.w * rect.width(), r.h * rect.height()),
            ));
        }
        if self.dw_tool == 0 {
            if let (Some(start), Some(pos)) = (self.dw_drag, resp.interact_pointer_pos()) {
                let cur = norm(pos);
                let nr = NormRect::from_drag(start.0, start.1, cur.0, cur.1);
                boxes.push(egui::Rect::from_min_size(
                    egui::pos2(
                        rect.left() + nr.x * rect.width(),
                        rect.top() + nr.y * rect.height(),
                    ),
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
            ui.painter().rect_filled(
                r,
                0.0,
                egui::Color32::from_rgba_unmultiplied(37, 99, 235, 70),
            );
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
                let rpx = self.dw_brush / 200.0 * rect.width().min(rect.height());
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

        crate::views::hint(
            ui,
            p,
            &format!(
                "{} 处框选 · {} 笔涂抹 · {}",
                self.dw_rects.len(),
                self.dw_strokes.len(),
                self.dw_preview_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
        );
    }
    pub(super) fn refresh_dw_mask(&mut self, ctx: &egui::Context) {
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
                self.dw_mask_tex =
                    Some(ctx.load_texture("dw-mask", img, egui::TextureOptions::LINEAR));
            }
        }
    }
}
