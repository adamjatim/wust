use std::path::Path;

use wust_core::WallpaperPlacement;

use crate::backends::{run_argv, BackendFailure};

/// Encodes an absolute Unix path into a percent-encoded `file://` URI suitable for `gsettings`.
pub fn file_uri_from_path(path: &Path) -> Result<String, BackendFailure> {
    use std::os::unix::ffi::OsStrExt;

    if !path.is_absolute() {
        return Err(BackendFailure::Permanent(format!(
            "Expected an absolute path for GNOME file URI, got: {}",
            path.display()
        )));
    }

    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        let unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/');
        if unreserved {
            uri.push(byte as char);
        } else {
            uri.push('%');
            uri.push(hex_upper(byte >> 4));
            uri.push(hex_upper(byte & 0x0f));
        }
    }
    Ok(uri)
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => unreachable!(),
    }
}

pub fn gnome_picture_options(placement: WallpaperPlacement) -> &'static str {
    match placement {
        WallpaperPlacement::Fill => "zoom",
        WallpaperPlacement::Fit => "scaled",
        WallpaperPlacement::Stretch => "stretched",
        WallpaperPlacement::Center => "centered",
    }
}

/// Applies a pre-rendered wallpaper on GNOME (Wayland and X11).
///
/// Updates both `picture-uri` and `picture-uri-dark` so Light and Dark mode stay in sync.
pub fn apply(rendered_path: &Path, placement: WallpaperPlacement) -> Result<(), BackendFailure> {
    let uri = file_uri_from_path(rendered_path)?;
    let options = gnome_picture_options(placement);

    run_argv(
        "gsettings",
        &["set", "org.gnome.desktop.background", "picture-uri", &uri],
    )?;
    run_argv(
        "gsettings",
        &[
            "set",
            "org.gnome.desktop.background",
            "picture-uri-dark",
            &uri,
        ],
    )?;
    run_argv(
        "gsettings",
        &[
            "set",
            "org.gnome.desktop.background",
            "picture-options",
            options,
        ],
    )?;
    Ok(())
}
