// release 构建使用 Windows GUI 子系统，双击 exe 不再附带黑色控制台窗口；
// debug 构建保留控制台，方便 cargo run 查看日志。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod browser;
mod config;
mod dialog;
mod file_assoc;
mod histogram;
mod icons;
mod image_cache;
mod metadata;
mod single_instance;
mod theme;
mod util;
mod viewer;

const APP_NAME: &str = "简单图片浏览器";

fn window_icon() -> Option<egui::IconData> {
    let rgba = image::load_from_memory(include_bytes!("../assets/icon_64.png"))
        .ok()?
        .to_rgba8();
    Some(egui::IconData {
        rgba: rgba.to_vec(),
        width: rgba.width(),
        height: rgba.height(),
    })
}

fn main() -> eframe::Result<()> {
    // 智能单实例：若已有窗口在运行，把本次传入的图片路径转发过去并激活它，本进程直接退出。
    let startup_args: Vec<String> = std::env::args().skip(1).collect();
    let instance = match single_instance::acquire(&startup_args) {
        Some(inst) => inst,
        None => return Ok(()),
    };
    let incoming = instance.incoming;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([720.0, 480.0])
        .with_drag_and_drop(true);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |_cc| Ok(Box::new(app::ViewerApp::new(startup_args, incoming)))),
    )
}
