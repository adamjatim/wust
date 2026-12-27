pub mod backends;
pub mod cache;
pub mod display;
pub mod session;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use wust_core::{
    render_wallpaper, FocalPoint, StaticWallpaperBackend, WallpaperPlacement,
    WallpaperPlatformError,
};

use backends::BackendFailure;
use session::{detect_session, DesktopSession, SessionEnv};

const FALLBACK_DISPLAY_SIZE: (u32, u32) = (1920, 1080);

/// Static wallpaper backend implementation for Linux desktop sessions.
pub struct LinuxWallpaperBackend;

impl StaticWallpaperBackend for LinuxWallpaperBackend {
    fn primary_display_size(&self) -> Option<(u32, u32)> {
        primary_display_size()
    }

    fn apply_static_wallpaper(
        &self,
        source: &Path,
        placement: WallpaperPlacement,
        focal: FocalPoint,
    ) -> Result<PathBuf, WallpaperPlatformError> {
        apply_static_wallpaper_with_placement(source, placement, focal)
    }
}

/// Queries the primary display dimensions for the active Linux session.
pub fn primary_display_size() -> Option<(u32, u32)> {
    let env = SessionEnv::from_process();
    let session = detect_session(&env).ok()?;
    display::query_primary_display_size(session, &env)
}

/// Renders and applies a static wallpaper for the active Linux desktop session.
pub fn apply_static_wallpaper_with_placement(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> Result<PathBuf, WallpaperPlatformError> {
    let env = SessionEnv::from_process();
    apply_with_env(source, placement, focal, &env)
        .map_err(|failure| WallpaperPlatformError::Backend(failure.into_message()))
}

fn retry_backend_op<T, F>(
    max_attempts: usize,
    retry_delay: Duration,
    mut op: F,
) -> Result<T, BackendFailure>
where
    F: FnMut() -> Result<T, BackendFailure>,
{
    let attempts = max_attempts.max(1);
    let mut last_failure = None;

    for attempt in 1..=attempts {
        match op() {
            Ok(value) => return Ok(value),
            Err(failure) => {
                let should_retry = failure.is_transient() && attempt < attempts;
                last_failure = Some(failure);
                if should_retry {
                    thread::sleep(retry_delay);
                } else {
                    break;
                }
            }
        }
    }

    Err(last_failure
        .unwrap_or_else(|| BackendFailure::Permanent("Wallpaper apply failed.".to_owned())))
}

/// Applies a static wallpaper with bounded retries for early-login startup races.
pub fn apply_static_wallpaper_with_retry(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
    max_attempts: usize,
    retry_delay: Duration,
) -> Result<PathBuf, WallpaperPlatformError> {
    let env = SessionEnv::from_process();
    retry_backend_op(max_attempts, retry_delay, || {
        apply_with_env(source, placement, focal, &env)
    })
    .map_err(|failure| WallpaperPlatformError::Backend(failure.into_message()))
}

fn ensure_rendered_cache(
    source: &Path,
    source_bytes: &[u8],
    cached_path: &Path,
    target_width: u32,
    target_height: u32,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> Result<bool, BackendFailure> {
    if fs::metadata(cached_path).is_ok_and(|meta| meta.is_file() && meta.len() > 0) {
        return Ok(true);
    }

    let decoded = image::load_from_memory(source_bytes).map_err(|err| {
        BackendFailure::Permanent(format!(
            "Could not decode source image {}: {err}",
            source.display()
        ))
    })?;
    let rendered = render_wallpaper(&decoded, target_width, target_height, placement, focal);
    cache::write_rendered_png_atomic(&rendered, cached_path)
        .map_err(|err| BackendFailure::Permanent(err.to_string()))?;
    Ok(false)
}

fn apply_with_env(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
    env: &SessionEnv,
) -> Result<PathBuf, BackendFailure> {
    let session = detect_session(env).map_err(|err| BackendFailure::Permanent(err.to_string()))?;
    let source_bytes = fs::read(source).map_err(|err| {
        BackendFailure::Permanent(format!(
            "Could not read source image {}: {err}",
            source.display()
        ))
    })?;

    let display_info = display::query_display_info(session, env);
    let (target_width, target_height) = display_info.primary_size.unwrap_or(FALLBACK_DISPLAY_SIZE);

    let cache_dir = env.cache_dir();
    let cached_path = cache::rendered_cache_path(
        &cache_dir,
        &source_bytes,
        target_width,
        target_height,
        placement,
        focal,
    );
    ensure_rendered_cache(
        source,
        &source_bytes,
        &cached_path,
        target_width,
        target_height,
        placement,
        focal,
    )?;

    match session {
        DesktopSession::Hyprland => {
            backends::hyprland::apply(&cached_path, env, &display_info.hyprland_monitors)?
        }
        DesktopSession::WlrootsWayland => backends::wlroots::apply(&cached_path)?,
        DesktopSession::KdePlasma => backends::kde::apply(&cached_path, placement)?,
        DesktopSession::Gnome => backends::gnome::apply(&cached_path, placement)?,
        DesktopSession::X11 => backends::x11::apply(&cached_path)?,
    }

    if let Some(rendered_dir) = cached_path.parent() {
        cache::prune_old_rendered(rendered_dir, &cached_path);
    }

    Ok(cached_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, GenericImageView};
    use std::ffi::OsStr;
    use tempfile::tempdir;

    #[test]
    fn detects_uwsm_managed_hyprland_session() {
        let env = SessionEnv {
            wayland_display: Some("wayland-1".to_owned()),
            xdg_session_type: Some("wayland".to_owned()),
            xdg_current_desktop: Some("Hyprland".to_owned()),
            hyprland_instance_signature: Some("abc123".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(detect_session(&env).unwrap(), DesktopSession::Hyprland);
    }

    #[test]
    fn detects_kde_gnome_wlroots_x11_and_headless() {
        let kde = SessionEnv {
            wayland_display: Some("wayland-0".to_owned()),
            xdg_current_desktop: Some("KDE".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(detect_session(&kde).unwrap(), DesktopSession::KdePlasma);

        let kde_x11 = SessionEnv {
            display: Some(":0".to_owned()),
            kde_full_session: Some("true".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(detect_session(&kde_x11).unwrap(), DesktopSession::KdePlasma);

        let gnome = SessionEnv {
            wayland_display: Some("wayland-0".to_owned()),
            xdg_current_desktop: Some("ubuntu:GNOME".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(detect_session(&gnome).unwrap(), DesktopSession::Gnome);

        let sway = SessionEnv {
            wayland_display: Some("wayland-1".to_owned()),
            xdg_current_desktop: Some("sway".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(
            detect_session(&sway).unwrap(),
            DesktopSession::WlrootsWayland
        );

        let x11 = SessionEnv {
            display: Some(":0".to_owned()),
            xdg_current_desktop: Some("i3".to_owned()),
            ..SessionEnv::default()
        };
        assert_eq!(detect_session(&x11).unwrap(), DesktopSession::X11);

        assert!(detect_session(&SessionEnv::default()).is_err());
    }

    #[test]
    fn parses_hyprctl_monitors_json_including_rotation() {
        let json = r#"[
            {"name":"HDMI-A-1","width":1920,"height":1080,"focused":false,"disabled":false,"transform":0},
            {"name":"DP-1","width":2560,"height":1440,"focused":true,"disabled":false,"transform":1},
            {"name":"OFF-1","width":800,"height":600,"focused":false,"disabled":true,"transform":0}
        ]"#;
        assert_eq!(
            display::parse_hyprctl_monitors_json(json),
            Some((1440, 2560))
        );
        assert_eq!(
            display::parse_hyprctl_monitor_names_json(json),
            vec!["HDMI-A-1".to_owned(), "DP-1".to_owned()]
        );
        assert_eq!(display::parse_hyprctl_monitors_json("[]"), None);
        assert_eq!(display::parse_hyprctl_monitors_json("not json"), None);
    }

    #[test]
    fn parses_kscreen_doctor_json_by_priority_and_current_mode() {
        let json = r#"{
            "outputs": [
                {
                    "enabled": true,
                    "priority": 2,
                    "currentModeId": "1",
                    "modes": [{"id":"1","size":{"width":1920,"height":1080}}]
                },
                {
                    "enabled": true,
                    "priority": 1,
                    "currentModeId": "2",
                    "modes": [
                        {"id":"1","size":{"width":1280,"height":720}},
                        {"id":"2","size":{"width":2560,"height":1600}}
                    ]
                }
            ]
        }"#;
        assert_eq!(display::parse_kscreen_doctor_json(json), Some((2560, 1600)));
        assert_eq!(display::parse_kscreen_doctor_json("{}"), None);
    }

    #[test]
    fn parses_xrandr_output_prefers_primary_active_mode() {
        let stdout = "\
Screen 0: minimum 320 x 200, current 4480 x 1440, maximum 16384 x 16384
HDMI-1 connected 1920x1080+0+0
   1920x1080     60.00*+
DP-1 connected primary 2560x1440+1920+0
   2560x1440    144.00*+
";
        assert_eq!(display::parse_xrandr_output(stdout), Some((2560, 1440)));
    }

    #[test]
    fn encodes_gnome_file_uri_and_rejects_relative_paths() {
        assert_eq!(
            backends::gnome::file_uri_from_path(Path::new("/tmp/my wall #1?%20.png")).unwrap(),
            "file:///tmp/my%20wall%20%231%3F%2520.png"
        );
        assert!(backends::gnome::file_uri_from_path(Path::new("relative.png")).is_err());
    }

    #[test]
    fn kde_fill_modes_and_quote_guard() {
        assert_eq!(
            backends::kde::kde_fill_mode(WallpaperPlacement::Fill),
            "preserveAspectCrop"
        );
        assert_eq!(
            backends::kde::kde_fill_mode(WallpaperPlacement::Fit),
            "preserveAspectFit"
        );
        assert_eq!(
            backends::kde::kde_fill_mode(WallpaperPlacement::Stretch),
            "stretch"
        );
        assert_eq!(
            backends::kde::kde_fill_mode(WallpaperPlacement::Center),
            "pad"
        );
        assert!(backends::kde::validate_kde_path(Path::new("/tmp/it's.png")).is_err());
    }

    #[test]
    fn hyprpaper_and_feh_argument_builders() {
        assert_eq!(
            backends::hyprland::hyprpaper_wallpaper_arg("", Path::new("/cache/wall.png")).unwrap(),
            ",/cache/wall.png,cover"
        );
        assert_eq!(
            backends::hyprland::hyprpaper_wallpaper_arg("eDP-1", Path::new("/cache/wall.png"))
                .unwrap(),
            "eDP-1,/cache/wall.png,cover"
        );
        assert!(
            backends::hyprland::hyprpaper_wallpaper_arg("", Path::new("/cache/a,b.png")).is_err()
        );
        assert!(
            backends::hyprland::hyprpaper_wallpaper_arg("a,b", Path::new("/cache/wall.png"))
                .is_err()
        );
        assert_eq!(
            backends::x11::feh_args(Path::new("/cache/wall.png")),
            [
                OsStr::new("--no-fehbg"),
                OsStr::new("--bg-fill"),
                OsStr::new("/cache/wall.png"),
            ]
        );
    }

    #[test]
    fn cache_key_changes_with_placement_and_atomic_write_prunes_old_files() {
        let temp = tempdir().unwrap();
        let src = b"fake-image-bytes";
        let path_a = cache::rendered_cache_path(
            temp.path(),
            src,
            1920,
            1080,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.5, 0.5),
        );
        let path_b = cache::rendered_cache_path(
            temp.path(),
            src,
            1920,
            1080,
            WallpaperPlacement::Fill,
            FocalPoint::new(0.2, 0.8).with_zoom(1.5),
        );
        assert_ne!(path_a, path_b);

        let image = DynamicImage::new_rgb8(8, 6);
        cache::write_rendered_png_atomic(&image, &path_a).unwrap();
        cache::write_rendered_png_atomic(&image, &path_b).unwrap();
        assert!(path_a.is_file());
        assert!(path_b.is_file());

        let loaded = image::open(&path_b).unwrap();
        assert_eq!(loaded.dimensions(), (8, 6));

        cache::prune_old_rendered(path_b.parent().unwrap(), &path_b);
        assert!(!path_a.exists());
        assert!(path_b.is_file());
    }

    #[test]
    fn parses_gdctl_show_output_primary_rotated_and_fallback() {
        let output = "\
Monitors:
├── Monitor DP-1 (Dell Inc. 23\")
│   └── Current mode
│       └── 1920x1080@60.000
└── Monitor eDP-1 (Built-in Display)
    └── Current mode
        └── 2560x1600@60.004

Logical monitors:
├── Logical monitor #1
│   ├── Position: 0, 0
│   ├── Scale: 1.0
│   ├── Transform: normal
│   ├── Primary: no
│   └── Monitors:
│       └── DP-1 (1920x1080@60.000)
└── Logical monitor #2
    ├── Position: 1920, 0
    ├── Scale: 1.0
    ├── Transform: 90
    ├── Primary: yes
    └── Monitors:
        └── eDP-1 (2560x1600@60.004)
";
        assert_eq!(display::parse_gdctl_show_output(output), Some((1600, 2560)));

        let monitor_only = "\
Monitors:
└── Monitor eDP-1 (Built-in Display)
    └── Current mode
        └── 1920x1200@60.000
";
        assert_eq!(
            display::parse_gdctl_show_output(monitor_only),
            Some((1920, 1200))
        );
        assert_eq!(display::parse_gdctl_show_output("no monitors"), None);
    }

    #[test]
    fn kde_evaluate_script_sets_plugin_image_fill_mode_and_reloads() {
        let script = backends::kde::kde_evaluate_script(
            "/home/user/.cache/wust/rendered/wallpaper-abc.png",
            WallpaperPlacement::Fit,
        );
        assert!(script.contains("org.kde.image"));
        assert!(script.contains("file:///home/user/.cache/wust/rendered/wallpaper-abc.png"));
        assert!(script.contains("writeConfig('FillMode', 1)"));
        assert!(script.contains("reloadConfig()"));
    }

    #[test]
    fn retry_backend_op_retries_only_transient_failures() {
        let mut attempts = 0usize;
        let recovered = retry_backend_op(4, Duration::ZERO, || {
            attempts += 1;
            if attempts < 3 {
                Err(BackendFailure::Transient("not ready".to_owned()))
            } else {
                Ok("applied")
            }
        });
        assert_eq!(recovered, Ok("applied"));
        assert_eq!(attempts, 3);

        let mut perm_attempts = 0usize;
        let perm = retry_backend_op(4, Duration::ZERO, || {
            perm_attempts += 1;
            Err::<(), _>(BackendFailure::Permanent("invalid image".to_owned()))
        });
        assert!(perm.is_err());
        assert_eq!(perm_attempts, 1);

        let mut not_found_attempts = 0usize;
        let not_found = retry_backend_op(4, Duration::ZERO, || {
            not_found_attempts += 1;
            Err::<(), _>(BackendFailure::NotFound("missing tool".to_owned()))
        });
        assert!(not_found.is_err());
        assert_eq!(not_found_attempts, 1);
    }

    #[test]
    fn ensure_rendered_cache_reuses_existing_file_without_redecoding() {
        let temp = tempdir().unwrap();
        let invalid_source_bytes = b"not-a-valid-image";
        let cached_path = cache::rendered_cache_path(
            temp.path(),
            invalid_source_bytes,
            1920,
            1080,
            WallpaperPlacement::Fill,
            FocalPoint::default(),
        );
        fs::create_dir_all(cached_path.parent().unwrap()).unwrap();
        fs::write(&cached_path, b"cached-png-placeholder").unwrap();

        let hit = ensure_rendered_cache(
            Path::new("unused.png"),
            invalid_source_bytes,
            &cached_path,
            1920,
            1080,
            WallpaperPlacement::Fill,
            FocalPoint::default(),
        )
        .expect("cache hit must skip image decode");
        assert!(hit);
        assert_eq!(fs::read(&cached_path).unwrap(), b"cached-png-placeholder");
    }
}
