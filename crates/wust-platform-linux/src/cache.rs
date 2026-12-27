use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::DynamicImage;
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use wust_core::{FocalPoint, WallpaperPlacement, WallpaperPlatformError};

/// Returns the deterministic cache path for a rendered static wallpaper.
///
/// Hashing the source bytes, target dimensions, and placement parameters ensures
/// every visual change produces a new filename, avoiding same-path reload stalls
/// in GNOME (`gsettings`) and KDE Plasma (`plasma-apply-wallpaperimage`).
pub fn rendered_cache_path(
    cache_dir: &Path,
    source_bytes: &[u8],
    target_width: u32,
    target_height: u32,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> PathBuf {
    let focal = FocalPoint::new(focal.x, focal.y).with_zoom(focal.zoom);
    let mut hasher = Sha256::new();
    hasher.update(source_bytes);
    hasher.update(target_width.to_le_bytes());
    hasher.update(target_height.to_le_bytes());
    let placement_tag: &[u8] = match placement {
        WallpaperPlacement::Fill => b"fill",
        WallpaperPlacement::Fit => b"fit",
        WallpaperPlacement::Stretch => b"stretch",
        WallpaperPlacement::Center => b"center",
    };
    hasher.update(placement_tag);
    hasher.update(focal.x.to_bits().to_le_bytes());
    hasher.update(focal.y.to_bits().to_le_bytes());
    hasher.update(focal.zoom.to_bits().to_le_bytes());

    let digest = hasher.finalize();
    let short_hex = format!("{digest:x}");
    cache_dir
        .join("rendered")
        .join(format!("wallpaper-{}.png", &short_hex[..16]))
}

/// Atomically writes a rendered PNG image to `target_path`.
pub fn write_rendered_png_atomic(
    image: &DynamicImage,
    target_path: &Path,
) -> Result<(), WallpaperPlatformError> {
    let parent = target_path.parent().ok_or_else(|| {
        WallpaperPlatformError::Backend(format!(
            "Rendered cache path has no parent directory: {}",
            target_path.display()
        ))
    })?;
    fs::create_dir_all(parent)?;

    let mut temp = NamedTempFile::new_in(parent)?;
    {
        let mut writer = std::io::BufWriter::new(temp.as_file_mut());
        let encoder =
            PngEncoder::new_with_quality(&mut writer, CompressionType::Fast, FilterType::Sub);
        image.write_with_encoder(encoder)?;
        writer.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist(target_path).map_err(|error| error.error)?;
    Ok(())
}

/// Removes stale `wallpaper-*.png` cache files while preserving `keep_path`.
pub fn prune_old_rendered(rendered_dir: &Path, keep_path: &Path) {
    let Ok(entries) = fs::read_dir(rendered_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep_path {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if name.starts_with("wallpaper-") && name.ends_with(".png") {
            let _ = fs::remove_file(path);
        }
    }
}
