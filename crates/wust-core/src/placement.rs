use image::{imageops, DynamicImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// How an image is placed into the target desktop dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperPlacement {
    /// Fill the entire target and crop overflow.
    #[default]
    Fill,
    /// Show the complete image, letterboxing unused space.
    Fit,
    /// Force the image to the target dimensions, changing its aspect ratio.
    Stretch,
    /// Keep source pixel dimensions and center the image on the target.
    Center,
}

/// Normalized focal position. Both coordinates are clamped to the 0.0–1.0 range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FocalPoint {
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_crop_zoom")]
    pub zoom: f32,
}

fn default_crop_zoom() -> f32 {
    1.0
}

impl Default for FocalPoint {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.0,
        }
    }
}

impl FocalPoint {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x: if x.is_finite() {
                x.clamp(0.0, 1.0)
            } else {
                0.5
            },
            y: if y.is_finite() {
                y.clamp(0.0, 1.0)
            } else {
                0.5
            },
            zoom: 1.0,
        }
    }

    /// Returns the same focal position with a bounded, aspect-preserving crop zoom.
    pub fn with_zoom(mut self, zoom: f32) -> Self {
        self.zoom = if zoom.is_finite() {
            zoom.clamp(1.0, 4.0)
        } else {
            1.0
        };
        self
    }
}

/// Renders an image to an exact desktop resolution using the selected placement.
///
/// Fill uses the focal point to choose which portion of an oversized source survives
/// the crop. Fit uses a black background for the unused area.
pub fn render_wallpaper(
    source: &DynamicImage,
    target_width: u32,
    target_height: u32,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> DynamicImage {
    let target_width = target_width.max(1);
    let target_height = target_height.max(1);
    let source_width = source.width().max(1);
    let source_height = source.height().max(1);
    let target_aspect = target_width as f64 / target_height as f64;
    let source_aspect = source_width as f64 / source_height as f64;
    let focal = FocalPoint::new(focal.x, focal.y).with_zoom(focal.zoom);

    match placement {
        WallpaperPlacement::Stretch => {
            if source_width == target_width && source_height == target_height {
                DynamicImage::ImageRgba8(source.to_rgba8())
            } else {
                DynamicImage::ImageRgba8(imageops::resize(
                    source,
                    target_width,
                    target_height,
                    imageops::FilterType::Lanczos3,
                ))
            }
        }
        WallpaperPlacement::Fill => {
            let (crop_width, crop_height) = if source_aspect > target_aspect {
                (
                    (source_height as f64 * target_aspect).round() as u32,
                    source_height,
                )
            } else {
                (
                    source_width,
                    (source_width as f64 / target_aspect).round() as u32,
                )
            };
            let crop_width =
                ((crop_width as f32 / focal.zoom).round() as u32).clamp(1, source_width);
            let crop_height =
                ((crop_height as f32 / focal.zoom).round() as u32).clamp(1, source_height);
            let max_x = source_width - crop_width;
            let max_y = source_height - crop_height;
            let x = ((focal.x * source_width as f32 - crop_width as f32 / 2.0).round() as i64)
                .clamp(0, max_x as i64) as u32;
            let y = ((focal.y * source_height as f32 - crop_height as f32 / 2.0).round() as i64)
                .clamp(0, max_y as i64) as u32;
            let cropped = source.crop_imm(x, y, crop_width, crop_height);
            if crop_width == target_width && crop_height == target_height {
                DynamicImage::ImageRgba8(cropped.to_rgba8())
            } else {
                DynamicImage::ImageRgba8(imageops::resize(
                    &cropped,
                    target_width,
                    target_height,
                    imageops::FilterType::Lanczos3,
                ))
            }
        }
        WallpaperPlacement::Fit => {
            let scale = (target_width as f64 / source_width as f64)
                .min(target_height as f64 / source_height as f64);
            let width = ((source_width as f64 * scale).round() as u32).clamp(1, target_width);
            let height = ((source_height as f64 * scale).round() as u32).clamp(1, target_height);
            let mut canvas =
                RgbaImage::from_pixel(target_width, target_height, Rgba([0, 0, 0, 255]));
            let left = ((target_width - width) / 2) as i64;
            let top = ((target_height - height) / 2) as i64;
            if width == source_width && height == source_height {
                imageops::overlay(&mut canvas, source, left, top);
            } else {
                let resized =
                    imageops::resize(source, width, height, imageops::FilterType::Lanczos3);
                imageops::overlay(&mut canvas, &resized, left, top);
            }
            DynamicImage::ImageRgba8(canvas)
        }
        WallpaperPlacement::Center => {
            let mut canvas =
                RgbaImage::from_pixel(target_width, target_height, Rgba([0, 0, 0, 255]));
            let left = (target_width as i64 - source_width as i64) / 2;
            let top = (target_height as i64 - source_height as i64) / 2;
            imageops::overlay(&mut canvas, source, left, top);
            DynamicImage::ImageRgba8(canvas)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    #[test]
    fn every_placement_returns_exact_target_dimensions() {
        let source = DynamicImage::new_rgb8(900, 1600);
        for mode in [
            WallpaperPlacement::Fill,
            WallpaperPlacement::Fit,
            WallpaperPlacement::Stretch,
            WallpaperPlacement::Center,
        ] {
            let output = render_wallpaper(&source, 1920, 1080, mode, FocalPoint::default());
            assert_eq!((output.width(), output.height()), (1920, 1080));
        }
    }

    #[test]
    fn fill_respects_horizontal_focal_point() {
        let mut source = RgbaImage::new(200, 100);
        for (x, _, pixel) in source.enumerate_pixels_mut() {
            *pixel = if x < 100 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            };
        }
        let source = DynamicImage::ImageRgba8(source);
        let left = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.0, 0.5),
        );
        let right = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(1.0, 0.5),
        );
        assert_eq!(left.get_pixel(50, 50), Rgba([255, 0, 0, 255]));
        assert_eq!(right.get_pixel(50, 50), Rgba([0, 0, 255, 255]));
    }

    #[test]
    fn fill_respects_vertical_focal_point_for_portrait_images() {
        let mut source = RgbaImage::new(100, 200);
        for (_, y, pixel) in source.enumerate_pixels_mut() {
            *pixel = if y < 100 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            };
        }
        let source = DynamicImage::ImageRgba8(source);
        let top = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.5, 0.0),
        );
        let bottom = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.5, 1.0),
        );
        assert_eq!(top.get_pixel(50, 50), Rgba([255, 0, 0, 255]));
        assert_eq!(bottom.get_pixel(50, 50), Rgba([0, 0, 255, 255]));
    }

    #[test]
    fn old_focal_point_manifest_defaults_crop_zoom_to_one() {
        let focal: FocalPoint =
            serde_json::from_str(r#"{"x":0.25,"y":0.75}"#).expect("legacy focal point");
        assert_eq!(focal, FocalPoint::new(0.25, 0.75));
    }

    #[test]
    fn crop_zoom_is_bounded_and_changes_fill_crop() {
        let focal = FocalPoint::new(0.5, 0.5).with_zoom(2.0);
        assert_eq!(focal.zoom, 2.0);
        assert_eq!(FocalPoint::new(0.5, 0.5).with_zoom(f32::NAN).zoom, 1.0);
    }

    #[test]
    fn crop_zoom_changes_the_visible_source_region() {
        let mut source = RgbaImage::new(400, 100);
        for (x, _, pixel) in source.enumerate_pixels_mut() {
            *pixel = Rgba([x as u8, 0, 0, 255]);
        }
        let source = DynamicImage::ImageRgba8(source);
        let normal = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.5, 0.5),
        );
        let zoomed = render_wallpaper(
            &source,
            100,
            100,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.5, 0.5).with_zoom(2.0),
        );
        assert!(zoomed.get_pixel(0, 50)[0] > normal.get_pixel(0, 50)[0]);
    }

    #[test]
    fn focal_point_is_clamped() {
        assert_eq!(
            FocalPoint::new(-2.0, 4.0),
            FocalPoint {
                x: 0.0,
                y: 1.0,
                zoom: 1.0,
            }
        );
    }

    #[test]
    fn matching_dimensions_preserve_exact_pixels() {
        let mut source = RgbaImage::new(4, 3);
        for (x, y, pixel) in source.enumerate_pixels_mut() {
            *pixel = Rgba([(x * 60) as u8, (y * 80) as u8, ((x + y) * 30) as u8, 255]);
        }
        let expected = source.clone();
        let source = DynamicImage::ImageRgba8(source);

        for mode in [
            WallpaperPlacement::Fill,
            WallpaperPlacement::Fit,
            WallpaperPlacement::Stretch,
        ] {
            let rendered = render_wallpaper(&source, 4, 3, mode, FocalPoint::default());
            assert_eq!(rendered.to_rgba8(), expected, "mismatch for {mode:?}");
        }
    }
}
