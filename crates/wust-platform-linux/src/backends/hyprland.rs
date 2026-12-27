use std::path::Path;

use crate::backends::{run_argv, wlroots, BackendFailure};
use crate::session::SessionEnv;

pub fn hyprpaper_wallpaper_arg(
    monitor: &str,
    rendered_path: &Path,
) -> Result<String, BackendFailure> {
    let path_str = rendered_path.to_str().ok_or_else(|| {
        BackendFailure::Permanent(format!(
            "Rendered wallpaper path is not valid UTF-8: {}",
            rendered_path.display()
        ))
    })?;
    if path_str.contains(',') {
        return Err(BackendFailure::Permanent(format!(
            "Rendered wallpaper path contains a comma unsupported by hyprctl hyprpaper: {path_str}"
        )));
    }
    if monitor.contains(',') {
        return Err(BackendFailure::Permanent(format!(
            "Monitor name contains a comma unsupported by hyprctl hyprpaper: {monitor}"
        )));
    }
    Ok(format!("{monitor},{path_str},cover"))
}

fn looks_like_hypr_error(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("invalid hyprpaper request")
        || lower.contains("failed to set wallpaper")
        || lower.contains("can't send:")
        || lower.contains("error:")
}

fn apply_single_hyprpaper_target(
    monitor: &str,
    rendered_path: &Path,
) -> Result<(), BackendFailure> {
    let arg = hyprpaper_wallpaper_arg(monitor, rendered_path)?;

    match run_argv("hyprctl", &["hyprpaper", "wallpaper", &arg]) {
        Ok(stdout) if !looks_like_hypr_error(&stdout) => Ok(()),
        Ok(stdout) => {
            let lower = stdout.to_ascii_lowercase();
            if lower.contains("not preloaded") {
                let path_str = rendered_path.to_str().ok_or_else(|| {
                    BackendFailure::Permanent(format!(
                        "Rendered wallpaper path is not valid UTF-8: {}",
                        rendered_path.display()
                    ))
                })?;
                apply_legacy_preloaded(monitor, path_str)
            } else if lower.contains("failed to connect") || lower.contains("is it running") {
                Err(BackendFailure::Transient(format!(
                    "`hyprctl hyprpaper` failed: {stdout}"
                )))
            } else {
                Err(BackendFailure::Permanent(format!(
                    "`hyprctl hyprpaper` failed: {stdout}"
                )))
            }
        }
        Err(failure) => {
            let msg = failure.clone().into_message().to_ascii_lowercase();
            if msg.contains("not preloaded") {
                let path_str = rendered_path.to_str().ok_or_else(|| {
                    BackendFailure::Permanent(format!(
                        "Rendered wallpaper path is not valid UTF-8: {}",
                        rendered_path.display()
                    ))
                })?;
                apply_legacy_preloaded(monitor, path_str)
            } else {
                Err(failure)
            }
        }
    }
}

fn apply_via_hyprpaper(rendered_path: &Path, monitors: &[String]) -> Result<(), BackendFailure> {
    if monitors.is_empty() {
        return apply_single_hyprpaper_target("", rendered_path);
    }

    // Apply explicitly to each enabled monitor so an existing per-monitor entry
    // in `hyprpaper` (e.g. `eDP-1`) is actually replaced, then update the
    // wildcard fallback for subsequently hotplugged outputs.
    for monitor in monitors {
        apply_single_hyprpaper_target(monitor, rendered_path)?;
    }
    let _ = apply_single_hyprpaper_target("", rendered_path);
    Ok(())
}

fn apply_legacy_preloaded(monitor: &str, path_str: &str) -> Result<(), BackendFailure> {
    let wallpaper_arg = format!("{monitor},{path_str}");
    run_argv("hyprctl", &["hyprpaper", "preload", path_str])?;
    run_argv("hyprctl", &["hyprpaper", "wallpaper", &wallpaper_arg])?;
    let _ = run_argv("hyprctl", &["hyprpaper", "unload", "unused"]);
    Ok(())
}

/// Applies a pre-rendered wallpaper on Hyprland.
///
/// Prefers `hyprctl hyprpaper wallpaper ",<path>,cover"` (compatible with
/// `hyprpaper` v0.8+ Hyprwire IPC) and falls back to pre-0.8 `preload` syntax if
/// needed. If `hyprpaper` is unavailable, attempts `awww`/`swww`.
pub fn apply(
    rendered_path: &Path,
    env: &SessionEnv,
    monitors: &[String],
) -> Result<(), BackendFailure> {
    let socket_missing = env
        .hyprpaper_socket_path()
        .is_some_and(|socket| !socket.exists());

    if socket_missing {
        if wlroots::apply(rendered_path).is_ok() {
            return Ok(());
        }
        return Err(BackendFailure::Transient(
            "Hyprland session detected, but neither hyprpaper IPC socket nor awww/swww daemon is available.".to_owned(),
        ));
    }

    match apply_via_hyprpaper(rendered_path, monitors) {
        Ok(()) => Ok(()),
        Err(hypr_err) => match wlroots::apply(rendered_path) {
            Ok(()) => Ok(()),
            Err(wlroots_err) => match hypr_err {
                BackendFailure::Transient(msg) => Err(BackendFailure::Transient(format!(
                    "{msg} (wlroots fallback: {})",
                    wlroots_err.into_message()
                ))),
                other => Err(BackendFailure::Permanent(format!(
                    "{} (wlroots fallback: {})",
                    other.into_message(),
                    wlroots_err.into_message()
                ))),
            },
        },
    }
}
