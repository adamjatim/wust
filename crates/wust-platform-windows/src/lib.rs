use std::path::{Path, PathBuf};

use thiserror::Error;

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
}

/// Converts an image to a persistent BMP cache and applies it as the Windows wallpaper.
#[cfg(windows)]
pub fn apply_static_wallpaper(source: &Path) -> Result<PathBuf, WallpaperError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let local_app_data =
        std::env::var_os("LOCALAPPDATA").ok_or(WallpaperError::MissingLocalAppData)?;
    let cache_dir = PathBuf::from(local_app_data).join("Wust");
    std::fs::create_dir_all(&cache_dir)?;

    let cached_path = cache_dir.join("wallpaper.bmp");
    image::open(source)?.save_with_format(&cached_path, image::ImageFormat::Bmp)?;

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
pub fn apply_static_wallpaper(_source: &Path) -> Result<PathBuf, WallpaperError> {
    Err(WallpaperError::UnsupportedPlatform)
}
