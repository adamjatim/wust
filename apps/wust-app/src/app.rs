use std::path::PathBuf;

use eframe::egui;
use wust_core::{load_image, FocalPoint, ImageInfo, WallpaperPlacement};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PreviewMode {
    #[default]
    Fit,
    Fill,
    ActualSize,
}

impl PreviewMode {
    fn label(self) -> &'static str {
        match self {
            Self::Fit => "Fit",
            Self::Fill => "Fill",
            Self::ActualSize => "Actual size",
        }
    }
}

#[derive(Default)]
pub struct WustApp {
    selected_path: Option<PathBuf>,
    image_info: Option<ImageInfo>,
    preview: Option<egui::TextureHandle>,
    preview_mode: PreviewMode,
    placement: WallpaperPlacement,
    focal_x: f32,
    focal_y: f32,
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

        match load_image(&path) {
            Ok(loaded) => {
                let rgba = loaded.image.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());

                self.preview = Some(context.load_texture(
                    "wallpaper-preview",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
                self.selected_path = Some(path);
                self.status = format!(
                    "Image ready · {} × {} · {}",
                    loaded.info.width, loaded.info.height, loaded.info.format
                );
                self.image_info = Some(loaded.info);
                self.preview_mode = PreviewMode::Fit;
            }
            Err(error) => {
                self.status = if self.selected_path.is_some() {
                    format!(
                        "Could not load selected image: {error} Previous valid selection is unchanged."
                    )
                } else {
                    format!("Could not load image: {error}")
                };
            }
        }
    }

    fn apply_wallpaper(&mut self) {
        let Some(path) = self.selected_path.as_deref() else {
            self.status = "Choose an image first.".to_owned();
            return;
        };

        match wust_platform_windows::apply_static_wallpaper_with_placement(
            path,
            self.placement,
            FocalPoint::new(self.focal_x, self.focal_y),
        ) {
            Ok(saved_path) => {
                self.status = format!("Wallpaper applied · {}", saved_path.display());
            }
            Err(error) => {
                self.status = format!("Could not apply wallpaper: {error}");
            }
        }
    }

    fn draw_preview(&self, ui: &mut egui::Ui, texture: &egui::TextureHandle) {
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let (viewport, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let image_size = texture.size_vec2().max(egui::vec2(1.0, 1.0));
        let image_aspect = image_size.x / image_size.y;
        let viewport_aspect = viewport.width() / viewport.height();

        let (image_rect, uv) = match self.preview_mode {
            PreviewMode::Fit => {
                let scale = (viewport.width() / image_size.x).min(viewport.height() / image_size.y);
                (
                    egui::Rect::from_center_size(viewport.center(), image_size * scale),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                )
            }
            PreviewMode::Fill => {
                let uv = if image_aspect > viewport_aspect {
                    let visible_width = viewport_aspect / image_aspect;
                    let margin = (1.0 - visible_width) / 2.0;
                    egui::Rect::from_min_max(egui::pos2(margin, 0.0), egui::pos2(1.0 - margin, 1.0))
                } else {
                    let visible_height = image_aspect / viewport_aspect;
                    let margin = (1.0 - visible_height) / 2.0;
                    egui::Rect::from_min_max(egui::pos2(0.0, margin), egui::pos2(1.0, 1.0 - margin))
                };
                (viewport, uv)
            }
            PreviewMode::ActualSize => (
                egui::Rect::from_center_size(viewport.center(), image_size),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            ),
        };

        ui.painter()
            .image(texture.id(), image_rect, uv, egui::Color32::WHITE);
    }
}

impl eframe::App for WustApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Wust");
                ui.separator();
                ui.label("Static wallpaper");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("v0.3 · Library & placement");
                });
            });
        });

        egui::TopBottomPanel::bottom("status").show(context, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Status");
                ui.separator();
                ui.label(if self.status.is_empty() {
                    "Choose an image to get started."
                } else {
                    &self.status
                });
            });
        });

        egui::SidePanel::left("controls")
            .resizable(false)
            .default_width(260.0)
            .show(context, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Wallpaper");
                    ui.add_space(4.0);
                    ui.label("Choose an image and review it before applying it to your desktop.");
                    ui.add_space(12.0);

                    if ui
                        .add_sized(
                            [ui.available_width(), 36.0],
                            egui::Button::new("Choose image…"),
                        )
                        .clicked()
                    {
                        self.choose_image(context);
                    }

                    let can_apply = self.selected_path.is_some();
                    if ui
                        .add_enabled(
                            can_apply,
                            egui::Button::new("Apply wallpaper")
                                .min_size(egui::vec2(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        self.apply_wallpaper();
                    }

                    ui.add_space(16.0);
                    ui.separator();
                    ui.add_space(8.0);

                    ui.heading("Preview");
                    egui::ComboBox::from_label("Preview mode")
                        .selected_text(self.preview_mode.label())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.preview_mode, PreviewMode::Fit, "Fit");
                            ui.selectable_value(&mut self.preview_mode, PreviewMode::Fill, "Fill");
                            ui.selectable_value(
                                &mut self.preview_mode,
                                PreviewMode::ActualSize,
                                "Actual size",
                            );
                        });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.heading("Wallpaper placement");
                    egui::ComboBox::from_label("Scaling mode")
                        .selected_text(match self.placement {
                            WallpaperPlacement::Fill => "Fill / crop",
                            WallpaperPlacement::Fit => "Fit",
                            WallpaperPlacement::Stretch => "Stretch",
                            WallpaperPlacement::Center => "Center",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.placement, WallpaperPlacement::Fill, "Fill / crop");
                            ui.selectable_value(&mut self.placement, WallpaperPlacement::Fit, "Fit");
                            ui.selectable_value(&mut self.placement, WallpaperPlacement::Stretch, "Stretch");
                            ui.selectable_value(&mut self.placement, WallpaperPlacement::Center, "Center");
                        });
                    if self.placement == WallpaperPlacement::Fill {
                        ui.label("Focal point · horizontal");
                        ui.add(egui::Slider::new(&mut self.focal_x, 0.0..=1.0).show_value(false));
                        ui.label("Focal point · vertical");
                        ui.add(egui::Slider::new(&mut self.focal_y, 0.0..=1.0).show_value(false));
                        ui.label("Move the focus toward the subject you want to keep visible.");
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.heading("Image details");

                    if let Some(info) = &self.image_info {
                        let file_name = info
                            .path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("Unknown");

                        ui.add_space(6.0);
                        ui.label("File");
                        ui.label(file_name);
                        ui.add_space(6.0);
                        ui.label("Dimensions");
                        ui.label(format!("{} × {} px", info.width, info.height));
                        ui.add_space(6.0);
                        ui.label("Format");
                        ui.label(&info.format);
                        ui.add_space(6.0);
                        ui.label("File size");
                        ui.label(format_bytes(info.file_size_bytes));
                    } else {
                        ui.add_space(6.0);
                        ui.label("No image selected.");
                    }
                });
            });

        egui::CentralPanel::default().show(context, |ui| {
            ui.add_space(4.0);
            if let Some(texture) = &self.preview {
                self.draw_preview(ui, texture);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Your wallpaper preview");
                        ui.add_space(6.0);
                        ui.label("Choose an image to see how it looks.");
                    });
                });
            }
        });
    }
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;

    if bytes as f64 >= MIB {
        format!("{:.2} MiB", bytes as f64 / MIB)
    } else if bytes as f64 >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn formats_byte_sizes_with_binary_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
    }
}
