#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([640.0, 480.0])
            .with_title("Wust"),
        ..Default::default()
    };

    eframe::run_native(
        "Wust",
        options,
        Box::new(|_creation_context| Ok(Box::<app::WustApp>::default())),
    )
}
