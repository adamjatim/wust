#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 800.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("Wust"),
        ..Default::default()
    };

    eframe::run_native(
        "Wust",
        options,
        Box::new(|creation_context| {
            Ok(Box::new(app::WustApp::from_creation_context(
                creation_context,
            )))
        }),
    )
}
