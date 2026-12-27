use std::path::{Path, PathBuf};
use std::time::Duration;

use wust_core::{FocalPoint, WallpaperPlacement, WallpaperPlatformError};

#[cfg(any(windows, target_os = "linux"))]
use wust_core::StaticWallpaperBackend;

/// Returns the primary display dimensions for the active platform, if available.
pub fn primary_display_size() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        wust_platform_windows::WindowsWallpaperBackend.primary_display_size()
    }
    #[cfg(target_os = "linux")]
    {
        wust_platform_linux::LinuxWallpaperBackend.primary_display_size()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// Renders and applies a static wallpaper for the active platform.
pub fn apply_static_wallpaper_with_placement(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> Result<PathBuf, WallpaperPlatformError> {
    #[cfg(windows)]
    {
        wust_platform_windows::WindowsWallpaperBackend
            .apply_static_wallpaper(source, placement, focal)
    }
    #[cfg(target_os = "linux")]
    {
        wust_platform_linux::LinuxWallpaperBackend.apply_static_wallpaper(source, placement, focal)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (source, placement, focal);
        Err(WallpaperPlatformError::UnsupportedPlatform)
    }
}

/// Applies a static wallpaper with bounded retries for early-login startup races.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn apply_static_wallpaper_with_retry(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
    max_attempts: usize,
    retry_delay: Duration,
) -> Result<PathBuf, WallpaperPlatformError> {
    #[cfg(target_os = "linux")]
    {
        wust_platform_linux::apply_static_wallpaper_with_retry(
            source,
            placement,
            focal,
            max_attempts,
            retry_delay,
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (max_attempts, retry_delay);
        apply_static_wallpaper_with_placement(source, placement, focal)
    }
}
