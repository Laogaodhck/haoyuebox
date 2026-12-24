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
mod pdf_watermark;
mod printing;
mod responsive;
mod single_instance;
mod state;
mod sysutil;
mod task;
mod text;
mod text_print;
mod theme;
mod ttf_subset;
mod views;
mod watermark;
mod word;

fn main() -> eframe::Result {
    diag::install_panic_hook();
    state::migrate_legacy_data();

    // 单实例：已有实例时提示并退出（设置 HAOYUE_ALLOW_MULTI=1 可跳过）
    let _instance = if std::env::var_os("HAOYUE_ALLOW_MULTI").is_some() {
        None
    } else {
        let guard = single_instance::acquire("Local\\HaoyueToolboxSingleInstance");
        if guard.is_none() {
            rfd::MessageDialog::new()
                .set_title("浩玥工具箱")
                .set_description("浩玥工具箱已在运行中，请切换到已打开的窗口。")
                .set_level(rfd::MessageLevel::Info)
                .show();
            return Ok(());
        }
        guard
    };

    let startup = state::Settings::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("浩玥工具箱")
        .with_inner_size([1240.0, 860.0])
        .with_min_inner_size([880.0, 540.0])
        .with_app_id("com.haoyue.idphoto");
    if let Some([w, h]) = startup.window_size {
        let w = w.clamp(880.0, 10000.0);
        let h = h.clamp(540.0, 10000.0);
        viewport = viewport.with_inner_size([w, h]);
    }
    if let Some([x, y]) = startup.window_pos {
        viewport = viewport.with_position(egui::pos2(x, y));
    }
    if startup.window_maximized {
        viewport = viewport.with_maximized(true);
    }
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
