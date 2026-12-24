use std::path::{Path, PathBuf};

use image::ImageFormat;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub file_size_bytes: u64,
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

/// Opens and validates an image supported by Wust.
pub fn validate_image(path: &Path) -> Result<ImageInfo, ImageValidationError> {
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
    Ok(ImageInfo {
        path: path.to_path_buf(),
        width: decoded.width(),
        height: decoded.height(),
        format: format!("{format:?}"),
        file_size_bytes: metadata.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_file() {
        let path = Path::new("this-file-should-not-exist-wust.png");
        assert!(matches!(
            validate_image(path),
            Err(ImageValidationError::NotAFile)
        ));
    }
}
