// release 构建使用 Windows GUI 子系统，双击 exe 不再附带黑色控制台窗口；
// debug 构建保留控制台，方便 cargo run 查看日志。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod browser;
mod config;
mod dialog;
mod histogram;
mod icons;
mod image_cache;
mod metadata;
mod theme;
mod util;
mod viewer;

const APP_NAME: &str = "简单图片浏览器";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([720.0, 480.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|_cc| Ok(Box::new(app::ViewerApp::new()))),
    )
}
