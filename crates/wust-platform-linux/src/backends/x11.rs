use std::ffi::OsStr;
use std::path::Path;

use crate::backends::{run_argv, BackendFailure};

pub fn feh_args(rendered_path: &Path) -> [&OsStr; 3] {
    [
        OsStr::new("--no-fehbg"),
        OsStr::new("--bg-fill"),
        rendered_path.as_os_str(),
    ]
}

/// Applies a pre-rendered wallpaper on classic X11 window managers.
///
/// Prefers `xwallpaper --zoom`, falling back to `feh --no-fehbg --bg-fill` so `feh`
/// does not write a competing `~/.fehbg` restore script.
pub fn apply(rendered_path: &Path) -> Result<(), BackendFailure> {
    let xwallpaper_args = [OsStr::new("--zoom"), rendered_path.as_os_str()];
    match run_argv("xwallpaper", &xwallpaper_args) {
        Ok(_) => Ok(()),
        Err(BackendFailure::NotFound(_)) => run_argv("feh", &feh_args(rendered_path)).map(|_| ()),
        Err(err) => Err(err),
    }
}
