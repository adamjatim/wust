use std::path::PathBuf;

use eframe::egui;
use wust_core::validate_image;

#[derive(Default)]
pub struct WustApp {
    selected_path: Option<PathBuf>,
    preview: Option<egui::TextureHandle>,
    status: String,
}

impl WustApp {
    fn choose_image(&mut self, context: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_file()
        else {
            return;
        };

        match validate_image(&path) {
            Ok(info) => match image::open(&path) {
                Ok(image) => {
                    let rgba = image.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image =
                        egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    self.preview = Some(context.load_texture(
                        "wallpaper-preview",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.selected_path = Some(path);
                    self.status = format!(
                        "Ready: {} × {} ({})",
                        info.width, info.height, info.format
                    );
                }
                Err(error) => self.status = format!("Could not load image: {error}"),
            },
            Err(error) => self.status = error.to_string(),
        }
    }

    fn apply_wallpaper(&mut self) {
        let Some(path) = self.selected_path.as_deref() else {
            self.status = "Choose an image first.".to_owned();
            return;
        };

        match wust_platform_windows::apply_static_wallpaper(path) {
            Ok(saved_path) => {
                self.status = format!("Wallpaper applied. Cached at {}", saved_path.display())
            }
            Err(error) => self.status = format!("Could not apply wallpaper: {error}"),
        }
    }
}

impl eframe::App for WustApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Wust");
                ui.label("Static wallpaper foundation");
            });
        });

        egui::CentralPanel::default().show(context, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Choose image…").clicked() {
                    self.choose_image(context);
                }

                let can_apply = self.selected_path.is_some();
                if ui
                    .add_enabled(can_apply, egui::Button::new("Apply wallpaper"))
                    .clicked()
                {
                    self.apply_wallpaper();
                }
            });

            ui.separator();

            if let Some(texture) = &self.preview {
                let available = ui.available_size();
                let image_size = texture.size_vec2();
                let scale = (available.x / image_size.x)
                    .min(available.y / image_size.y)
                    .min(1.0);
                let display_size = image_size * scale.max(0.01);
                ui.centered_and_justified(|ui| {
                    ui.image((texture.id(), display_size));
                });
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("Choose an image to see its preview.");
                });
            }

            ui.separator();
            if let Some(path) = &self.selected_path {
                ui.label(path.display().to_string());
            }
            ui.label(&self.status);
        });
    }
}
