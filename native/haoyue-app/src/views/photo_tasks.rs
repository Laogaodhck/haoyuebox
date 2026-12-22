//! Photo tool sub-page logic: format conversion, target-size compression, compose.

use super::*;

impl PhotoView {
    pub(super) fn run_convert(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
        let total = items.len();
        self.batch_note.clear();
        self.job = Some(Job::spawn_ctx("图片转换", now, total, move |ctx| {
            let work = |item: &(PathBuf, String)| -> Result<BatchRow, String> {
                let (src, out_name) = item;
                let before = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
                let img = encode::load(src)?;
                let out = dir.join(out_name);
                match fmt {
                    ConvFmt::Jpeg => encode::save(&out, &img, Format::Jpeg, quality, 300, bg)?,
                    ConvFmt::Png => encode::save(&out, &img, Format::Png, quality, 300, bg)?,
                    ConvFmt::Webp => encode::save(&out, &img, Format::WebP, quality, 300, bg)?,
                }
                let after = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                Ok(BatchRow {
                    name: out_name.clone(),
                    before,
                    after,
                })
            };
            let (results, cancelled) = parallel_chunks(&items, &ctx, work);
            let mut rows = Vec::new();
            for r in results {
                match r {
                    Ok(row) => rows.push(row),
                    Err(_) if cancelled => {}
                    Err(e) => return JobOutcome::Batch(Err(e)),
                }
            }
            JobOutcome::Batch(Ok((rows, cancelled)))
        }));
        let _ = toast;
        let _ = ctx;
    }
    pub(super) fn run_compress(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let items: Vec<PathBuf> = self.compress_items.iter().map(|i| i.path.clone()).collect();
        let fmt = self.compress_fmt;
        let quality = self.compress_quality;
        let edge = self.compress_edge;
        let target_mode = self.compress_mode == 1;
        let target_bytes = (self.compress_target_kb.max(1) as u64) * 1024;
        let now = now_secs();
        let total = items.len();
        self.batch_note.clear();
        self.job = Some(Job::spawn_ctx("图片压缩", now, total, move |ctx| {
            let work = |src: &PathBuf| -> Result<BatchRow, String> {
                let before = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
                let img = encode::load(src)?;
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
                let bytes = if target_mode {
                    encode::encode_to_target(
                        &img,
                        out_fmt,
                        target_bytes,
                        300,
                        [255, 255, 255],
                        edge,
                    )?
                    .bytes
                } else {
                    let img = if edge > 0 {
                        encode::limit_edge(&img, edge)
                    } else {
                        img
                    };
                    encode::encode(&img, out_fmt, quality, 300, [255, 255, 255])?
                };
                std::fs::write(&out, bytes).map_err(|e| format!("写入文件失败：{e}"))?;
                let after = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                Ok(BatchRow {
                    name: out_name,
                    before,
                    after,
                })
            };
            let (results, cancelled) = parallel_chunks(&items, &ctx, work);
            let mut rows = Vec::new();
            for r in results {
                match r {
                    Ok(row) => rows.push(row),
                    Err(_) if cancelled => {}
                    Err(e) => return JobOutcome::Batch(Err(e)),
                }
            }
            JobOutcome::Batch(Ok((rows, cancelled)))
        }));
        let _ = toast;
        let _ = ctx;
    }
    pub(super) fn ui_compose(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        ui.horizontal_top(|ui| {
            crate::views::pane(ui, p, self.pane_width, |ui| {
                crate::views::section_title(ui, p, "合成设置");
                if crate::views::primary_button(ui, p, "选择图片…").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("图片", &["jpg", "jpeg", "png", "webp", "bmp"])
                        .pick_files()
                    {
                        self.compose_items = pick_items(files);
                        self.compose_image = None;
                        self.compose_tex = None;
                    }
                }
                crate::views::hint(ui, p, &format!("已选择 {} 张", self.compose_items.len()));
                crate::views::divider(ui, p);
                crate::views::form_row(ui, p, "拼接方式", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.compose_mode, Mode::Horizontal, "横向");
                        ui.selectable_value(&mut self.compose_mode, Mode::Vertical, "纵向");
                        ui.selectable_value(&mut self.compose_mode, Mode::Grid, "网格");
                    });
                });
                if self.compose_mode == Mode::Grid {
                    crate::views::form_row(ui, p, "列数", |ui| {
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
                crate::views::slider_row(ui, p, "间距", |ui| {
                    ui.add(egui::Slider::new(&mut self.compose_gap, 0..=60).suffix(" px"));
                });
                crate::views::form_row(ui, p, "背景颜色", |ui| {
                    let mut bg = egui::Color32::from_rgb(
                        self.compose_bg[0],
                        self.compose_bg[1],
                        self.compose_bg[2],
                    );
                    if ui.color_edit_button_srgba(&mut bg).changed() {
                        self.compose_bg = [bg.r(), bg.g(), bg.b()];
                    }
                });
                crate::views::divider(ui, p);
                ui.horizontal(|ui| {
                    if crate::views::icon_button(ui, p, "清空").clicked() {
                        self.compose_items.clear();
                        self.compose_image = None;
                        self.compose_tex = None;
                    }
                    let can = !self.compose_items.is_empty();
                    if crate::views::primary_button_enabled(ui, p, can, "生成并保存").clicked()
                    {
                        self.save_compose(toast, ctx);
                    }
                });
                crate::views::hint(ui, p, "合成结果以 PNG 无损保存");
            });
            crate::views::pane_handle(ui, p, &mut self.pane_width);
            crate::views::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    crate::views::section_title(ui, p, "合成预览");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(img) = &self.compose_image {
                            crate::views::chip(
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
                    crate::views::empty_state(ui, p, "暂无预览", "选择图片后会自动生成合成预览");
                    return;
                }
                self.ensure_compose_preview(ctx);
                match self.compose_tex.clone() {
                    Some(tex) => {
                        crate::views::figure(ui, p, &tex);
                    }
                    None => crate::views::empty_state(ui, p, "暂无预览", "请检查所选图片"),
                }
            });
        });
    }
    pub(super) fn ensure_compose_preview(&mut self, ctx: &egui::Context) {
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
        if let Some(out) = edit::compose_images(
            &images,
            self.compose_mode,
            cols,
            self.compose_gap,
            self.compose_bg,
        ) {
            let preview = encode::limit_edge(&out, 1400);
            set_texture(ctx, &mut self.compose_tex, "photo-compose", &preview);
            self.compose_image = Some(out);
        }
    }
    pub(super) fn save_compose(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
