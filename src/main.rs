mod app;
mod browser;
mod config;
mod dialog;
mod histogram;
mod image_cache;
mod metadata;
mod theme;
mod util;
mod viewer;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("映界 · Image Viewer")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([720.0, 480.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "映界 · Image Viewer",
        options,
        Box::new(|_cc| Ok(Box::new(app::ViewerApp::new()))),
    )
}
