//! 文档工具大块子功能：水印刷新、PDF 任务、PDF 阅读器渲染与排版。
//! 通过 `impl DocsView` 访问主模块私有字段，避免单文件过长。

use super::*;

impl DocsView {
    pub(super) fn ui_watermark(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        ui.horizontal_top(|ui| {
            crate::views::pane(ui, p, self.pane_width, |ui| {
                crate::views::section_title(ui, p, "水印设置");
                crate::views::toolbar(ui, |ui| {
                    if crate::views::icon_button(ui, p, "选择图片 / PDF…").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("图片 / PDF", &["pdf", "jpg", "jpeg", "png", "webp", "bmp"])
                            .pick_files()
                        {
                            self.wm_files = files;
                        }
                    }
                    if crate::views::icon_button(ui, p, "清空").clicked() {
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
                crate::views::hint(
                    ui,
                    p,
                    &if pdf_n > 0 {
                        format!("已选择 {} 个文件（含 PDF {pdf_n} 个）", self.wm_files.len())
                    } else {
                        format!("已选择 {} 个文件", self.wm_files.len())
                    },
                );
                crate::views::form_row(ui, p, "水印类型", |ui| {
                    ui.selectable_value(&mut self.wm_mode, 0, "文字水印");
                    ui.selectable_value(&mut self.wm_mode, 1, "图片水印");
                });
                crate::views::form_row(ui, p, "PDF 文字层", |ui| {
                    ui.checkbox(&mut self.wm_keep_text, "保留文字层（矢量叠加）");
                });
                if self.wm_keep_text {
                    crate::views::hint(
                        ui,
                        p,
                        &if self.wm_mode == 0 {
                            "PDF 以矢量文字叠加：文字可选可搜索、体积增量小；缺字体或缺字时自动回退栅格重建".to_owned()
                        } else {
                            "PDF 以图像对象叠加（保留文字层）：透明通道写入 SMask，文字可选可搜索；失败时自动回退栅格重建".to_owned()
                        },
                    );
                }
                if self.wm_mode == 0 {
                    crate::views::form_row(ui, p, "水印文字", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.wm_text).desired_width(140.0));
                    });
                    crate::views::slider_row(ui, p, "字号", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.wm_size, 2..=30)
                                .suffix("% 短边")
                                .fixed_decimals(0),
                        );
                    });
                    crate::views::form_row(ui, p, "颜色", |ui| {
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
                    crate::views::toolbar(ui, |ui| {
                        if crate::views::icon_button(ui, p, "选择水印图片…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp"])
                                .pick_file()
                            {
                                self.wm_image = Some(path);
                            }
                        }
                    });
                    crate::views::hint(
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
                    crate::views::slider_row(ui, p, "缩放", |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.wm_scale_pct, 10..=60)
                                .suffix("% 短边")
                                .fixed_decimals(0),
                        );
                    });
                }
                crate::views::slider_row(ui, p, "不透明度", |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.wm_opacity, 5..=100).suffix("%"),
                    );
                });
                crate::views::slider_row(ui, p, "旋转角度", |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.wm_rotate, 0.0..=360.0)
                            .suffix("°")
                            .fixed_decimals(0),
                    );
                });
                crate::views::form_row(ui, p, "位置", |ui| {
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
                    crate::views::form_row(ui, p, "平铺列数", |ui| {
                        ui.add(egui::DragValue::new(&mut self.wm_cols).range(1..=8));
                    });
                }
                crate::views::divider(ui, p);
                let ready = !self.wm_files.is_empty()
                    && self.wm_job.is_none()
                    && if self.wm_mode == 0 {
                        !self.wm_text.trim().is_empty()
                    } else {
                        self.wm_image.is_some()
                    };
                if crate::views::primary_button_enabled(ui, p, ready, "加水印并另存").clicked() {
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
                    let keep_text = self.wm_keep_text;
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
                        let mut fallback = 0usize;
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
                                if keep_text {
                                    let applied = if opts.mode == 0 {
                                        crate::pdf_watermark::apply_text_watermark(path, &opts)
                                    } else {
                                        match mark_img.as_ref() {
                                            Some(m) => crate::pdf_watermark::apply_image_watermark(
                                                path, &opts, m,
                                            ),
                                            None => Err("请选择水印图片".to_owned()),
                                        }
                                    };
                                    if let Ok((bytes, page_n)) = applied {
                                        let target = out_dir.join(format!("{stem}.pdf"));
                                        if std::fs::write(&target, bytes).is_ok() {
                                            pdf_pages += page_n;
                                            pdfs += 1;
                                        } else {
                                            skipped += 1;
                                        }
                                        continue;
                                    }
                                    fallback += 1;
                                }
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
                        if fallback > 0 {
                            msg.push_str(&format!("（{fallback} 个 PDF 已回退栅格模式）"));
                        }
                        Ok(msg)
                    }));
                }
                if self.wm_job.is_some() {
                    crate::views::busy_row(ui, p, "处理中…");
                }
                if !self.wm_note.is_empty() {
                    crate::views::hint(ui, p, &self.wm_note);
                }
                let _ = toast;
                let _ = ctx;
            });
            crate::views::pane_handle(ui, p, &mut self.pane_width);
            crate::views::work(ui, p, |ui| {
                crate::views::section_title(ui, p, "水印预览");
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
                crate::views::hint(ui, p, "A4 纸面预览 · 实际按原图 / PDF 页面尺寸等比绘制");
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
                crate::views::hint(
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
                    crate::views::hint(ui, p, "请先选择水印图片");
                }
            });
        });
    }
    pub(super) fn run_pdf_merge(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
    pub(super) fn run_pdf_split(&mut self, toast: &mut Toast, ctx: &egui::Context) {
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
    pub(super) fn run_pdf_extract_range(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let expr = self.pdf_pages.clone();
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "output".to_owned());
        let Some(target) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(format!("{stem}-提取.pdf"))
            .save_file()
        else {
            return;
        };
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("提取指定页", now, move || {
            let (bytes, pages) = crate::pdf::extract_by_ranges(&src, &expr)?;
            std::fs::write(&target, bytes).map_err(|e| format!("写入失败：{e}"))?;
            Ok(format!("已提取 {} 页到 {}", pages.len(), target.display()))
        }));
        let _ = toast;
        let _ = ctx;
    }
    pub(super) fn run_pdf_extract_text(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let expr = self.pdf_pages.clone();
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "output".to_owned());
        let Some(target) = rfd::FileDialog::new()
            .add_filter("文本", &["txt"])
            .set_file_name(format!("{stem}.txt"))
            .save_file()
        else {
            return;
        };
        let now = now_secs();
        self.pdf_job = Some(Job::spawn("导出文本", now, move || {
            let doc = lopdf::Document::load(&src).map_err(|e| format!("读取失败：{e}"))?;
            let total = doc.get_pages().len() as u32;
            let selected = if expr.trim().is_empty() {
                None
            } else {
                let pages = crate::pdf::parse_ranges(&expr, total);
                if pages.is_empty() {
                    return Err("页码范围无效".to_owned());
                }
                Some(pages)
            };
            let text = crate::pdf::extract_text(&src, selected.as_deref())?;
            if text.trim().is_empty() {
                return Err("未提取到文本（可能是扫描件，请使用 OCR 识别）".to_owned());
            }
            std::fs::write(&target, text.as_bytes()).map_err(|e| format!("写入失败：{e}"))?;
            Ok(format!(
                "已提取 {} 字符到 {}",
                text.chars().count(),
                target.display()
            ))
        }));
        let _ = toast;
        let _ = ctx;
    }
    pub(super) fn run_pdf_compress(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let Some(target) = rfd::FileDialog::new()
            .set_file_name(format!(
                "{}_压缩.pdf",
                src.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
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
    pub(super) fn run_pdf_rotate(&mut self, degrees: i64, toast: &mut Toast, ctx: &egui::Context) {
        let Some(src) = self.pdf_files.first().cloned() else {
            return;
        };
        let Some(target) = rfd::FileDialog::new()
            .set_file_name(format!(
                "{}_旋转{degrees}度.pdf",
                src.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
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
    pub(super) fn ui_read_pdf(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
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
                self.read_fit_width = false;
            }
            if zoom_out {
                self.read_zoom = (self.read_zoom - 0.1).max(0.5);
                self.read_fit_width = false;
            }
        }
        ui.horizontal_top(|ui| {
            crate::views::pane(ui, p, self.pane_width, |ui| {
                crate::views::section_title(ui, p, "PDF 阅读器");
                if crate::views::primary_button(ui, p, "打开 PDF…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PDF 文档", &["pdf"])
                        .pick_file()
                    {
                        match crate::pdf::page_count(&path) {
                            Ok(n) if n > 0 => {
                                self.read_sizes =
                                    crate::pdf::page_sizes_pt(&path).unwrap_or_default();
                                self.read_doc = Some(path.clone());
                                self.read_total = n as usize;
                                self.read_page = 0;
                                self.read_zoom = 1.0;
                                self.read_fit_width = true;
                                self.read_key = None;
                                self.read_pending = None;
                                self.read_rx = None;
                                self.read_tex = None;
                                self.read_note.clear();
                                self.read_thumb_cancel.store(true, Ordering::Relaxed);
                                self.read_thumb_cancel = Arc::new(AtomicBool::new(false));
                                self.read_thumbs.clear();
                                self.read_thumb_rx = None;
                                self.read_next_tex = None;
                                self.read_next_rx = None;
                                if self.read_show_thumbs {
                                    self.start_read_thumbs(&path, n as usize, ctx);
                                }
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
                    crate::views::hint(ui, p, &crate::views::elide(&name, 30));
                    crate::views::divider(ui, p);
                    crate::views::form_row(ui, p, "页码", |ui| {
                        let mut page1 = self.read_page + 1;
                        if ui
                            .add(egui::DragValue::new(&mut page1).range(1..=self.read_total.max(1)))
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
                    crate::views::toolbar(ui, |ui| {
                        if crate::views::icon_button_enabled(ui, p, self.read_page > 0, "上一页")
                            .clicked()
                        {
                            self.read_page -= 1;
                        }
                        if crate::views::icon_button_enabled(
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
                    crate::views::divider(ui, p);
                    crate::views::form_row(ui, p, "缩放", |ui| {
                        if crate::views::icon_button(ui, p, "缩小").clicked() {
                            self.read_zoom = (self.read_zoom - 0.1).max(0.5);
                            self.read_fit_width = false;
                        }
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.read_zoom * 100.0))
                                .size(fs::SMALL)
                                .color(p.text),
                        );
                        if crate::views::icon_button(ui, p, "放大").clicked() {
                            self.read_zoom = (self.read_zoom + 0.1).min(3.0);
                            self.read_fit_width = false;
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.read_fit_width, "适应宽度")
                            .clicked()
                        {
                            self.read_fit_width = true;
                        }
                        if crate::views::icon_button(ui, p, "实际大小（100%）").clicked() {
                            self.read_zoom = 1.0;
                            self.read_fit_width = false;
                        }
                    });
                    crate::views::form_row(ui, p, "侧栏", |ui| {
                        ui.checkbox(&mut self.read_show_thumbs, "显示页面缩略图");
                    });
                    crate::views::hint(
                        ui,
                        p,
                        "← / → 或 PageUp / PageDown 翻页 · Home / End 首末页 · Ctrl + 滚轮缩放",
                    );
                } else {
                    crate::views::hint(ui, p, "选择 PDF 文件后可逐页阅读、缩放与跳页");
                }
                if !self.read_note.is_empty() {
                    crate::views::hint(ui, p, &self.read_note);
                }
            });
            crate::views::pane_handle(ui, p, &mut self.pane_width);
            crate::views::work(ui, p, |ui| {
                if self.read_doc.is_none() {
                    crate::views::empty_state(
                        ui,
                        p,
                        "尚未打开 PDF",
                        "点击左侧「打开 PDF…」选择文档",
                    );
                    return;
                }
                let show_thumbs = self.read_show_thumbs && ui.available_width() >= 480.0;
                let full_w = ui.available_width();
                let thumb_w = 108.0;
                let content_w = if show_thumbs {
                    (full_w - thumb_w - 12.0).max(220.0)
                } else {
                    full_w
                };
                if show_thumbs && self.read_thumb_rx.is_none() && self.read_thumbs.is_empty() {
                    if let Some(path) = self.read_doc.clone() {
                        self.start_read_thumbs(&path, self.read_total, ctx);
                    }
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
                    self.read_fit_width = false;
                }
                if self.read_fit_width {
                    if let Some((pw, _)) = self.read_sizes.get(self.read_page).copied() {
                        if pw > 1.0 {
                            let target = (content_w - 36.0).max(120.0);
                            self.read_zoom = (target / (pw * 4.0 / 3.0)).clamp(0.5, 3.0);
                        }
                    }
                }
                self.ensure_read_render(ctx);
                crate::views::section_title(ui, p, "页面预览");
                crate::views::hint(
                    ui,
                    p,
                    &format!(
                        "第 {} / {} 页 · {:.0}%{}",
                        self.read_page + 1,
                        self.read_total.max(1),
                        self.read_zoom * 100.0,
                        if self.read_fit_width {
                            " · 适应宽度"
                        } else {
                            ""
                        }
                    ),
                );
                ui.add_space(6.0);
                let avail_h = (ui.available_height() - 6.0).max(160.0);
                let mut jump: Option<usize> = None;
                ui.horizontal_top(|ui| {
                    if show_thumbs {
                        ui.allocate_ui_with_layout(
                            egui::vec2(thumb_w, avail_h),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("pdf-thumb-scroll")
                                    .max_height(avail_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for i in 0..self.read_total {
                                            let selected = i == self.read_page;
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(92.0, 122.0),
                                                egui::Sense::click(),
                                            );
                                            let fill = if selected {
                                                p.accent.gamma_multiply(0.10)
                                            } else {
                                                p.canvas
                                            };
                                            ui.painter().rect_filled(
                                                rect,
                                                egui::CornerRadius::same(4),
                                                fill,
                                            );
                                            let sc = if selected { p.accent } else { p.border };
                                            let sw = if selected { 2.0_f32 } else { 1.0_f32 };
                                            ui.painter().rect_stroke(
                                                rect,
                                                egui::CornerRadius::same(4),
                                                egui::Stroke::new(sw, sc),
                                                egui::StrokeKind::Inside,
                                            );
                                            if let Some(tex) = self.read_thumbs.get(&i) {
                                                let sz = tex.size_vec2();
                                                let k = ((rect.width() - 8.0) / sz.x)
                                                    .min((rect.height() - 8.0) / sz.y)
                                                    .max(0.0);
                                                let img_rect = egui::Rect::from_center_size(
                                                    rect.center(),
                                                    sz * k,
                                                );
                                                ui.painter().image(
                                                    tex.id(),
                                                    img_rect,
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(0.0, 0.0),
                                                        egui::pos2(1.0, 1.0),
                                                    ),
                                                    egui::Color32::WHITE,
                                                );
                                            } else {
                                                ui.painter().text(
                                                    rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "…",
                                                    egui::FontId::proportional(14.0),
                                                    p.text_dim,
                                                );
                                            }
                                            if resp.clicked() {
                                                jump = Some(i);
                                            }
                                            ui.add_space(2.0);
                                            ui.label(
                                                egui::RichText::new(format!("{}", i + 1))
                                                    .size(fs::SMALL)
                                                    .color(if selected {
                                                        p.accent
                                                    } else {
                                                        p.text_dim
                                                    }),
                                            );
                                            ui.add_space(4.0);
                                        }
                                    });
                            },
                        );
                        ui.add_space(8.0);
                    }
                    ui.allocate_ui_with_layout(
                        egui::vec2(content_w, avail_h),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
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
                                                    let (rect, _) = ui.allocate_exact_size(
                                                        size,
                                                        egui::Sense::hover(),
                                                    );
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
                                                crate::views::busy_row(ui, p, "正在渲染页面…");
                                            }
                                        });
                                });
                        },
                    );
                });
                if let Some(i) = jump {
                    self.read_page = i;
                }
            });
        });
    }
    pub(super) fn ensure_read_render(&mut self, ctx: &egui::Context) {
        let Some(path) = self.read_doc.clone() else {
            return;
        };
        let zkey = (self.read_zoom * 100.0).round() as u32;
        let key = (self.read_page, zkey);
        if self.read_key == Some(key) {
            self.spawn_read_prefetch(ctx, path, key);
            return;
        }
        if self.read_pending.is_some() {
            return;
        }
        if let Some((pk, tex)) = self.read_next_tex.as_ref() {
            if *pk == key {
                self.read_key = Some(key);
                self.read_tex = Some(tex.clone());
                self.read_note.clear();
                self.read_next_tex = None;
                self.spawn_read_prefetch(ctx, path, key);
                return;
            }
        }
        self.read_pending = Some(key);
        self.read_tex = None;
        let dpi = ((120.0 * self.read_zoom).round() as u32).clamp(72, 600);
        let page = self.read_page as u32 + 1;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result =
                crate::pdf_render::render_pdf(&path, dpi, Some((page, page))).and_then(|v| {
                    v.into_iter()
                        .next()
                        .ok_or_else(|| "没有渲染出页面".to_owned())
                });
            let _ = tx.send((key, result));
        });
        self.read_rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
    pub(super) fn spawn_read_prefetch(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        cur: (usize, u32),
    ) {
        let next = self.read_page + 1;
        if next >= self.read_total || self.read_next_rx.is_some() {
            return;
        }
        let next_key = (next, cur.1);
        if self.read_next_tex.as_ref().map(|(k, _)| *k) == Some(next_key) {
            return;
        }
        let dpi = ((120.0 * (cur.1 as f32 / 100.0)).round() as u32).clamp(72, 600);
        let page = next as u32 + 1;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result =
                crate::pdf_render::render_pdf(&path, dpi, Some((page, page))).and_then(|v| {
                    v.into_iter()
                        .next()
                        .ok_or_else(|| "没有渲染出页面".to_owned())
                });
            let _ = tx.send((next_key, result));
        });
        self.read_next_rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
    }
    pub(super) fn start_read_thumbs(
        &mut self,
        path: &std::path::Path,
        total: usize,
        ctx: &egui::Context,
    ) {
        if total == 0 || self.read_thumb_rx.is_some() {
            return;
        }
        let path = path.to_path_buf();
        let cancel = self.read_thumb_cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.read_thumb_rx = Some(rx);
        std::thread::spawn(move || {
            let batch: u32 = 12;
            let total_u = total as u32;
            let mut start: u32 = 1;
            while start <= total_u {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let end = (start + batch - 1).min(total_u);
                match crate::pdf_render::render_pdf(&path, 72, Some((start, end))) {
                    Ok(imgs) => {
                        if cancel.load(Ordering::Relaxed) {
                            return;
                        }
                        for (i, img) in imgs.into_iter().enumerate() {
                            let idx = (start as usize - 1) + i;
                            if idx >= total {
                                break;
                            }
                            let (w, h) = img.dimensions();
                            let longest = w.max(h).max(1);
                            let small = if longest > 120 {
                                let k = 120.0 / longest as f32;
                                let nw = ((w as f32 * k).round() as u32).max(1);
                                let nh = ((h as f32 * k).round() as u32).max(1);
                                image::imageops::resize(
                                    &img,
                                    nw,
                                    nh,
                                    image::imageops::FilterType::Triangle,
                                )
                            } else {
                                img
                            };
                            if tx.send((idx, Ok(small))).is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        for idx in (start as usize - 1)..(end as usize) {
                            if tx.send((idx, Err(e.clone()))).is_err() {
                                return;
                            }
                        }
                    }
                }
                start = end + 1;
            }
        });
        ctx.request_repaint();
    }
}
