//! 首页：软件声明 + 快捷入口 + 模块导航卡片。
//!
//! 结构分三层：海报区（标题 + 快捷按钮）→ 声明 → 模块网格（列数随宽度自适应）。

use crate::state::Module;
use crate::theme::{fs, radius, Palette};

#[derive(Default)]
pub struct HomeView;

impl HomeView {
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, module: &mut Module) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // 内容居中，最大宽度 1000，窗口再宽也不拉成长条
            let avail = ui.available_width();
            let content_w = avail.min(1000.0);
            let pad = ((avail - content_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    self.hero(ui, p, module);
                    ui.add_space(12.0);
                    self.notice(ui, p);
                    ui.add_space(16.0);
                    self.grid(ui, p, module);
                    ui.add_space(20.0);
                });
            });
        });
    }

    /// 海报区：标题、说明与三个最常用入口。
    fn hero(&mut self, ui: &mut egui::Ui, p: &Palette, module: &mut Module) {
        egui::Frame::new()
            .fill(p.panel)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(egui::CornerRadius::same(radius::XL))
            .inner_margin(egui::Margin::symmetric(22, 20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (logo, _) =
                        ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(logo, egui::CornerRadius::same(radius::LG), p.accent);
                    ui.painter().text(
                        logo.center(),
                        egui::Align2::CENTER_CENTER,
                        "浩",
                        egui::FontId::proportional(fs::HERO),
                        egui::Color32::WHITE,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("浩玥工具箱")
                                .size(fs::HERO)
                                .strong()
                                .color(p.text),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Rust 原生桌面版 v{} · 全部照片与文档都在本机处理",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .size(fs::SMALL)
                            .color(p.text_dim),
                        );
                    });
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    for (label, target) in [
                        ("开始抠图", Module::Photo),
                        ("证件排版", Module::Sheet),
                        ("文档识别", Module::Docs),
                    ] {
                        if super::primary_button(ui, p, label).clicked() {
                            *module = target;
                        }
                    }
                });
            });
    }

    /// 声明区：三行要点，不再占满整块卡片。
    fn notice(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::Frame::new()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(egui::CornerRadius::same(radius::LG))
            .inner_margin(egui::Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                super::section_title(ui, p, "软件声明");
                for line in [
                    "纯本地离线运行，照片与文档均不上传、不收集任何数据。",
                    "AI 抠图使用本地模型推理，断网也可完整使用。",
                    "免费使用，仅供学习用途，请勿用于非法用途。",
                ] {
                    ui.horizontal(|ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 2.0, p.accent.gamma_multiply(0.8));
                        ui.label(egui::RichText::new(line).size(fs::SMALL).color(p.text_dim));
                    });
                }
            });
    }

    /// 模块网格：按可用宽度选择列数（3 / 2 / 1）。
    fn grid(&mut self, ui: &mut egui::Ui, p: &Palette, module: &mut Module) {
        super::section_title(ui, p, "功能模块");
        ui.add_space(6.0);

        let cards: [(&str, &str, &str, Module); 6] = [
            (
                "照",
                "照片工具",
                "AI 抠图换底 · 证件规格 · 300DPI 导出",
                Module::Photo,
            ),
            (
                "排",
                "排版工具",
                "模板排版 · 逐张份数 · 分页导出与打印",
                Module::Sheet,
            ),
            (
                "批",
                "批量工具",
                "批量重命名 · 去水印 · 格式转换 · 体积优化",
                Module::Batch,
            ),
            (
                "文",
                "文档工具",
                "文字识别 · PDF 工具 · 转换与水印 · 文档打印",
                Module::Docs,
            ),
            (
                "压",
                "压缩工具",
                "7z / ZIP 压缩与 16 种格式解压",
                Module::Archive,
            ),
            (
                "系",
                "系统工具",
                "网络检测 · 打印机 · 软件卸载 · 垃圾清理",
                Module::System,
            ),
        ];
        let avail = ui.available_width();
        let cols = if avail >= 840.0 {
            3
        } else if avail >= 520.0 {
            2
        } else {
            1
        };
        let gap = 10.0;
        let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor();

        for row in cards.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (idx, (badge, title, desc, target)) in row.iter().enumerate() {
                    if super::module_card(ui, p, badge, title, desc, card_w).clicked() {
                        *module = *target;
                    }
                    if idx + 1 < row.len() {
                        ui.add_space(gap);
                    }
                }
            });
            ui.add_space(gap);
        }
    }
}
