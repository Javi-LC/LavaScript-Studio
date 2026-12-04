#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod curve_editor;
mod interaction;
mod network;
mod timeline;
mod viewport;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("LavaScript Studio")
            .with_inner_size([1500.0, 940.0])
            .with_min_inner_size([1000.0, 680.0]),
        vsync: true,
        ..Default::default()
    };
    eframe::run_native(
        "LavaScript Studio",
        options,
        Box::new(|cc| Ok(Box::new(app::Studio::new(cc)))),
    )
}
