use std::path::Path;

use wust_core::WallpaperPlacement;

use crate::backends::{run_argv, BackendFailure};

/// Maps Wust placement modes to `plasma-apply-wallpaperimage --fill-mode` values.
///
/// Verified against `KDE/plasma-workspace/wallpapers/image/plasma-apply-wallpaperimage.cpp`:
/// `stretch` (0), `preserveAspectFit` (1), `preserveAspectCrop` (2), `pad` (6).
pub fn kde_fill_mode(placement: WallpaperPlacement) -> &'static str {
    match placement {
        WallpaperPlacement::Fill => "preserveAspectCrop",
        WallpaperPlacement::Fit => "preserveAspectFit",
        WallpaperPlacement::Stretch => "stretch",
        WallpaperPlacement::Center => "pad",
    }
}

pub fn kde_fill_mode_code(placement: WallpaperPlacement) -> u8 {
    match placement {
        WallpaperPlacement::Stretch => 0,
        WallpaperPlacement::Fit => 1,
        WallpaperPlacement::Fill => 2,
        WallpaperPlacement::Center => 6,
    }
}

pub fn validate_kde_path(rendered_path: &Path) -> Result<String, BackendFailure> {
    let path_str = rendered_path.to_str().ok_or_else(|| {
        BackendFailure::Permanent(format!(
            "Rendered wallpaper path is not valid UTF-8: {}",
            rendered_path.display()
        ))
    })?;
    if path_str.contains('\'') {
        return Err(BackendFailure::Permanent(format!(
            "KDE plasma-apply-wallpaperimage rejects paths containing single quotes: {path_str}"
        )));
    }
    Ok(path_str.to_owned())
}

pub fn kde_evaluate_script(path_str: &str, placement: WallpaperPlacement) -> String {
    let code = kde_fill_mode_code(placement);
    format!(
        "for (var key in desktops()) {{ var d = desktops()[key]; d.wallpaperPlugin = 'org.kde.image'; d.currentConfigGroup = ['Wallpaper', 'org.kde.image', 'General']; d.writeConfig('Image', 'file://{path_str}'); d.writeConfig('FillMode', {code}); d.reloadConfig(); }}"
    )
}

/// Applies a pre-rendered wallpaper on KDE Plasma (Wayland and X11).
pub fn apply(rendered_path: &Path, placement: WallpaperPlacement) -> Result<(), BackendFailure> {
    let path_str = validate_kde_path(rendered_path)?;
    let fill_mode = kde_fill_mode(placement);

    match run_argv(
        "plasma-apply-wallpaperimage",
        &["--fill-mode", fill_mode, &path_str],
    ) {
        Ok(_) => Ok(()),
        Err(BackendFailure::NotFound(_)) => {
            let script = kde_evaluate_script(&path_str, placement);
            let args = [
                "org.kde.plasmashell",
                "/PlasmaShell",
                "org.kde.PlasmaShell.evaluateScript",
                &script,
            ];
            match run_argv("qdbus6", &args) {
                Ok(_) => Ok(()),
                Err(BackendFailure::NotFound(_)) => run_argv("qdbus", &args).map(|_| ()),
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err),
    }
}
