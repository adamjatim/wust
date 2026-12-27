use std::path::{Path, PathBuf};
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

use image::{DynamicImage, ImageFormat};
use thiserror::Error;

mod placement;
mod platform;
mod virtual_desktop;
pub use placement::{render_wallpaper, FocalPoint, WallpaperPlacement};
pub use platform::{StaticWallpaperBackend, WallpaperPlatformError};
pub use virtual_desktop::{
    DesktopWallpaperAssignment, LiveWallpaperMode, VirtualDesktopSettings,
    VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION,
};

#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub file_size_bytes: u64,
}

pub struct LoadedImage {
    pub info: ImageInfo,
    pub image: DynamicImage,
}

#[derive(Debug, Error)]
pub enum ImageValidationError {
    #[error("The selected path is not a file.")]
    NotAFile,
    #[error("Unsupported image type. Use PNG, JPEG, WebP, or BMP.")]
    UnsupportedFormat,
    #[error("Could not read image: {0}")]
    Decode(#[from] image::ImageError),
    #[error("Could not access file metadata: {0}")]
    Metadata(#[from] std::io::Error),
}

/// Opens, validates, and decodes an image supported by Wust.
pub fn load_image(path: &Path) -> Result<LoadedImage, ImageValidationError> {
    if !path.is_file() {
        return Err(ImageValidationError::NotAFile);
    }

    let metadata = path.metadata()?;
    let reader = image::ImageReader::open(path)?;
    let reader = reader.with_guessed_format()?;
    let format = reader
        .format()
        .ok_or(ImageValidationError::UnsupportedFormat)?;

    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Bmp
    ) {
        return Err(ImageValidationError::UnsupportedFormat);
    }

    let decoded = reader.decode()?;
    let info = ImageInfo {
        path: path.to_path_buf(),
        width: decoded.width(),
        height: decoded.height(),
        format: format!("{format:?}"),
        file_size_bytes: metadata.len(),
    };

    Ok(LoadedImage {
        info,
        image: decoded,
    })
}

/// Validates an image and returns its metadata.
pub fn validate_image(path: &Path) -> Result<ImageInfo, ImageValidationError> {
    load_image(path).map(|loaded| loaded.info)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_png_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!("wust-test-{}-{nonce}.png", std::process::id()))
    }

    #[test]
    fn rejects_missing_file() {
        let path = Path::new("this-file-should-not-exist-wust.png");
        assert!(matches!(
            validate_image(path),
            Err(ImageValidationError::NotAFile)
        ));
    }

    #[test]
    fn loads_image_and_reports_matching_metadata() {
        let path = temporary_png_path();
        let source = DynamicImage::new_rgb8(2, 3);
        source
            .save_with_format(&path, ImageFormat::Png)
            .expect("test image should be saved");

        let loaded = load_image(&path).expect("test image should load");

        assert_eq!(loaded.info.width, 2);
        assert_eq!(loaded.info.height, 3);
        assert_eq!(loaded.info.format, "Png");
        assert_eq!(loaded.image.width(), loaded.info.width);
        assert_eq!(loaded.image.height(), loaded.info.height);
        assert_eq!(
            loaded.info.file_size_bytes,
            std::fs::metadata(&path)
                .expect("test image metadata should be available")
                .len()
        );

        std::fs::remove_file(path).expect("test image should be removed");
    }
}
