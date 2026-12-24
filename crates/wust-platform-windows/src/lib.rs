use std::path::{Path, PathBuf};

use thiserror::Error;
use wust_core::{FocalPoint, WallpaperPlacement};
#[cfg(windows)]
use wust_core::render_wallpaper;

#[derive(Debug, Error)]
pub enum WallpaperError {
    #[error("This operation is only supported on Windows.")]
    UnsupportedPlatform,
    #[error("Could not determine the local application data directory.")]
    MissingLocalAppData,
    #[error("Filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image conversion failed: {0}")]
    Image(#[from] image::ImageError),
    #[error("Windows rejected the wallpaper update request.")]
    WindowsApi,
    #[error("Could not determine the primary display resolution.")]
    MissingDisplayResolution,
}

/// Returns the primary display dimensions when running on Windows.
#[cfg(windows)]
pub fn primary_display_size() -> Option<(u32, u32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    (width > 0 && height > 0).then_some((width as u32, height as u32))
}

#[cfg(not(windows))]
pub fn primary_display_size() -> Option<(u32, u32)> {
    None
}

/// Applies a wallpaper using Fill placement and a centered focal point.
pub fn apply_static_wallpaper(source: &Path) -> Result<PathBuf, WallpaperError> {
    apply_static_wallpaper_with_placement(
        source,
        WallpaperPlacement::Fill,
        FocalPoint::default(),
    )
}

/// Renders the source to the primary display resolution before applying it.
///
/// The placement engine is shared with preview code so that preview and output
/// use the same crop/focal-point rules.
#[cfg(windows)]
pub fn apply_static_wallpaper_with_placement(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> Result<PathBuf, WallpaperError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE,
        SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let local_app_data =
        std::env::var_os("LOCALAPPDATA").ok_or(WallpaperError::MissingLocalAppData)?;
    let cache_dir = PathBuf::from(local_app_data).join("Wust");
    std::fs::create_dir_all(&cache_dir)?;

    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return Err(WallpaperError::MissingDisplayResolution);
    }

    let source_image = image::open(source)?;
    let rendered = render_wallpaper(&source_image, width as u32, height as u32, placement, focal);
    let cached_path = cache_dir.join("wallpaper.bmp");
    rendered.save_with_format(&cached_path, image::ImageFormat::Bmp)?;

    let wide_path: Vec<u16> = cached_path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide_path.as_ptr().cast_mut().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };

    if result == 0 {
        return Err(WallpaperError::WindowsApi);
    }
    Ok(cached_path)
}

#[cfg(not(windows))]
pub fn apply_static_wallpaper_with_placement(
    _source: &Path,
    _placement: WallpaperPlacement,
    _focal: FocalPoint,
) -> Result<PathBuf, WallpaperError> {
    Err(WallpaperError::UnsupportedPlatform)
}
