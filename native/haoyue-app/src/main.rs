//! 浩玥工具箱 Rust 原生桌面端入口。
//!
//! 纯本地离线：无网络依赖、无后端服务，窗口直接加载内置资源。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod archive_icons;
mod assets;
mod diag;
mod ocr;
mod ocr_enhance;
mod office;
mod pdf;
mod pdf_render;
mod printing;
mod state;
mod task;
mod text;
mod text_print;
mod theme;
mod views;
mod watermark;
mod word;

fn main() -> eframe::Result {
    diag::install_panic_hook();
    state::migrate_legacy_data();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("浩玥工具箱")
        .with_inner_size([1240.0, 860.0])
        .with_min_inner_size([880.0, 540.0])
        .with_app_id("com.haoyue.idphoto");
    if let Some(icon) = theme::load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "浩玥工具箱",
        options,
        Box::new(|cc| Ok(Box::new(app::HaoyueApp::new(cc)))),
    )
}
