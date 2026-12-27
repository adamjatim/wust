use std::path::PathBuf;

use wust_core::WallpaperPlatformError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopSession {
    Hyprland,
    KdePlasma,
    Gnome,
    WlrootsWayland,
    X11,
}

#[derive(Debug, Clone, Default)]
pub struct SessionEnv {
    pub wayland_display: Option<String>,
    pub display: Option<String>,
    pub xdg_session_type: Option<String>,
    pub xdg_current_desktop: Option<String>,
    pub desktop_session: Option<String>,
    pub hyprland_instance_signature: Option<String>,
    pub kde_full_session: Option<String>,
    pub xdg_runtime_dir: Option<PathBuf>,
    pub xdg_cache_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
}

impl SessionEnv {
    pub fn from_process() -> Self {
        let non_empty = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            wayland_display: non_empty("WAYLAND_DISPLAY"),
            display: non_empty("DISPLAY"),
            xdg_session_type: non_empty("XDG_SESSION_TYPE"),
            xdg_current_desktop: non_empty("XDG_CURRENT_DESKTOP"),
            desktop_session: non_empty("DESKTOP_SESSION"),
            hyprland_instance_signature: non_empty("HYPRLAND_INSTANCE_SIGNATURE"),
            kde_full_session: non_empty("KDE_FULL_SESSION"),
            xdg_runtime_dir: std::env::var_os("XDG_RUNTIME_DIR")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            xdg_cache_home: std::env::var_os("XDG_CACHE_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            home: std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
        }
    }

    pub fn is_wayland(&self) -> bool {
        self.wayland_display.is_some()
            || self
                .xdg_session_type
                .as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case("wayland"))
    }

    pub fn has_x11(&self) -> bool {
        self.display.is_some()
            || self
                .xdg_session_type
                .as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case("x11"))
    }

    pub fn desktop_tokens(&self) -> Vec<String> {
        let mut tokens = Vec::new();
        if let Some(current) = self.xdg_current_desktop.as_deref() {
            for part in current.split(':') {
                let normalized = part.trim().to_ascii_lowercase();
                if !normalized.is_empty() {
                    tokens.push(normalized);
                }
            }
        }
        tokens
    }

    pub fn cache_dir(&self) -> PathBuf {
        if let Some(dir) = self.xdg_cache_home.as_deref() {
            if dir.is_absolute() {
                return dir.join("wust");
            }
        }
        if let Some(home) = self.home.as_deref() {
            return home.join(".cache").join("wust");
        }
        PathBuf::from(".").join("wust")
    }

    pub fn hyprpaper_socket_path(&self) -> Option<PathBuf> {
        let runtime = self.xdg_runtime_dir.as_deref()?;
        let sig = self.hyprland_instance_signature.as_deref()?;
        Some(runtime.join("hypr").join(sig).join(".hyprpaper.sock"))
    }
}

/// Classifies the active Linux desktop session using environment variables.
///
/// Handles uwsm-managed sessions such as `DESKTOP_SESSION=hyprland-uwsm` with
/// `XDG_CURRENT_DESKTOP=Hyprland` and `HYPRLAND_INSTANCE_SIGNATURE` set.
pub fn detect_session(env: &SessionEnv) -> Result<DesktopSession, WallpaperPlatformError> {
    if !env.is_wayland() && !env.has_x11() {
        return Err(WallpaperPlatformError::Backend(
            "No active Wayland or X11 display session detected (WAYLAND_DISPLAY and DISPLAY are unset)."
                .to_owned(),
        ));
    }

    if env.hyprland_instance_signature.is_some() {
        return Ok(DesktopSession::Hyprland);
    }

    let tokens = env.desktop_tokens();
    if tokens.iter().any(|token| token == "hyprland") {
        return Ok(DesktopSession::Hyprland);
    }
    if tokens
        .iter()
        .any(|token| token == "kde" || token == "plasma")
        || env
            .kde_full_session
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    {
        return Ok(DesktopSession::KdePlasma);
    }
    if tokens.iter().any(|token| token == "gnome") {
        return Ok(DesktopSession::Gnome);
    }

    if env.is_wayland() {
        return Ok(DesktopSession::WlrootsWayland);
    }

    Ok(DesktopSession::X11)
}
