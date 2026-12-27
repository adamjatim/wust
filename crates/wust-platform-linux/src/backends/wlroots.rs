use std::path::Path;

use crate::backends::{run_argv, BackendFailure};

/// Applies a pre-rendered wallpaper on wlroots-based Wayland compositors via
/// `awww` (formerly `swww`), falling back to legacy `swww`.
pub fn apply(rendered_path: &Path) -> Result<(), BackendFailure> {
    let awww_args = [
        rendered_path.as_os_str(),
        std::ffi::OsStr::new("--resize"),
        std::ffi::OsStr::new("crop"),
    ];
    let mut cmd_args = Vec::with_capacity(1 + awww_args.len());
    cmd_args.push(std::ffi::OsStr::new("img"));
    cmd_args.extend(awww_args);

    match run_argv("awww", &cmd_args) {
        Ok(_) => Ok(()),
        Err(awww_err) => match run_argv("swww", &cmd_args) {
            Ok(_) => Ok(()),
            Err(swww_err) => {
                if matches!(
                    (&awww_err, &swww_err),
                    (BackendFailure::NotFound(_), BackendFailure::NotFound(_))
                ) {
                    Err(BackendFailure::NotFound(
                        "Neither `awww` nor `swww` was found on PATH.".to_owned(),
                    ))
                } else if awww_err.is_transient() || swww_err.is_transient() {
                    Err(BackendFailure::Transient(format!(
                        "{}; {}",
                        awww_err.into_message(),
                        swww_err.into_message()
                    )))
                } else {
                    Err(BackendFailure::Permanent(format!(
                        "{}; {}",
                        awww_err.into_message(),
                        swww_err.into_message()
                    )))
                }
            }
        },
    }
}
