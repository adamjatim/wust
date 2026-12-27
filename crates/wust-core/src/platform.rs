use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::{FocalPoint, WallpaperPlacement};

/// Typed errors returned by static wallpaper platform backends.
#[derive(Debug, Error)]
pub enum WallpaperPlatformError {
    #[error("Static wallpaper application is not supported on this platform.")]
    UnsupportedPlatform,
    #[error("Could not determine the {0} directory.")]
    MissingDirectory(&'static str),
    #[error("Could not determine the primary display resolution.")]
    MissingDisplayResolution,
    #[error("Filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image conversion failed: {0}")]
    Image(#[from] image::ImageError),
    #[error("{0}")]
    Backend(String),
}

/// Platform-specific static wallpaper operations.
pub trait StaticWallpaperBackend {
    /// Returns the primary display dimensions in pixels when available.
    fn primary_display_size(&self) -> Option<(u32, u32)>;

    /// Renders and applies a static wallpaper using the given placement and focal point.
    ///
    /// Returns the persisted rendered output path on success.
    fn apply_static_wallpaper(
        &self,
        source: &Path,
        placement: WallpaperPlacement,
        focal: FocalPoint,
    ) -> Result<PathBuf, WallpaperPlatformError>;
}
