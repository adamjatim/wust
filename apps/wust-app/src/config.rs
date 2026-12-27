use std::env;
use std::path::PathBuf;

pub const DEFAULT_WINDOW_WIDTH: f32 = 1180.0;
pub const DEFAULT_WINDOW_HEIGHT: f32 = 800.0;
pub const DEFAULT_MIN_WINDOW_WIDTH: f32 = 900.0;
pub const DEFAULT_MIN_WINDOW_HEIGHT: f32 = 620.0;

pub const DEFAULT_PREVIEW_MAX_DIMENSION: u32 = 1280;
pub const DEFAULT_THUMBNAIL_WIDTH: u32 = 240;
pub const DEFAULT_THUMBNAIL_HEIGHT: u32 = 140;
pub const DEFAULT_THUMBNAIL_CACHE_ENTRIES: usize = 256;
pub const DEFAULT_THUMBNAIL_WORKERS: usize = 2;
pub const DEFAULT_CROP_ZOOM_MAX: f32 = 4.0;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub log_file: Option<PathBuf>,
    pub libmpv_path: Option<PathBuf>,
    pub live_muted: bool,
    pub live_looping: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub min_window_width: f32,
    pub min_window_height: f32,
    pub preview_max_dimension: u32,
    pub thumbnail_width: u32,
    pub thumbnail_height: u32,
    pub thumbnail_cache_entries: usize,
    pub thumbnail_workers: usize,
    pub crop_zoom_max: f32,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let data_dir = env_path("WUST_DATA_DIR").unwrap_or_else(default_data_dir);
        let cache_dir = env_path("WUST_CACHE_DIR").unwrap_or_else(|| data_dir.clone());

        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let default_log_dir = if cfg!(debug_assertions) {
            workspace_root.join("logs").join("dev")
        } else {
            data_dir.join("logs")
        };

        Self {
            data_dir,
            cache_dir,
            log_dir: env_path("WUST_LOG_DIR").unwrap_or(default_log_dir),
            log_file: env_path("WUST_LOG_FILE"),
            libmpv_path: env_path("WUST_LIBMPV_PATH"),
            live_muted: env_bool("WUST_LIVE_MUTED", true),
            live_looping: env_bool("WUST_LIVE_LOOPING", true),
            window_width: env_f32("WUST_WINDOW_WIDTH", DEFAULT_WINDOW_WIDTH, 640.0, 7680.0),
            window_height: env_f32(
                "WUST_WINDOW_HEIGHT",
                DEFAULT_WINDOW_HEIGHT,
                480.0,
                4320.0,
            ),
            min_window_width: env_f32(
                "WUST_MIN_WINDOW_WIDTH",
                DEFAULT_MIN_WINDOW_WIDTH,
                480.0,
                7680.0,
            ),
            min_window_height: env_f32(
                "WUST_MIN_WINDOW_HEIGHT",
                DEFAULT_MIN_WINDOW_HEIGHT,
                360.0,
                4320.0,
            ),
            preview_max_dimension: env_u32(
                "WUST_PREVIEW_MAX_DIMENSION",
                DEFAULT_PREVIEW_MAX_DIMENSION,
                256,
                8192,
            ),
            thumbnail_width: env_u32("WUST_THUMBNAIL_WIDTH", DEFAULT_THUMBNAIL_WIDTH, 64, 1024),
            thumbnail_height: env_u32(
                "WUST_THUMBNAIL_HEIGHT",
                DEFAULT_THUMBNAIL_HEIGHT,
                64,
                1024,
            ),
            thumbnail_cache_entries: env_usize(
                "WUST_THUMBNAIL_CACHE_ENTRIES",
                DEFAULT_THUMBNAIL_CACHE_ENTRIES,
                16,
                4096,
            ),
            thumbnail_workers: env_usize(
                "WUST_THUMBNAIL_WORKERS",
                DEFAULT_THUMBNAIL_WORKERS,
                1,
                8,
            ),
            crop_zoom_max: env_f32(
                "WUST_CROP_ZOOM_MAX",
                DEFAULT_CROP_ZOOM_MAX,
                1.0,
                16.0,
            ),
        }
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn default_data_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(local_app_data) = env_path("LOCALAPPDATA") {
            return local_app_data.join("Wust");
        }
    }

    if let Some(xdg_data_home) = env_path("XDG_DATA_HOME") {
        return xdg_data_home.join("wust");
    }

    if let Some(home) = env_path("HOME") {
        let preferred = home.join(".local").join("share").join("wust");
        let legacy = home.join(".local").join("share").join("Wust");
        if !preferred.exists() && legacy.exists() {
            return legacy;
        }
        return preferred;
    }

    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".wust-data")
}

fn env_bool(name: &str, default: bool) -> bool {
    env::var(name)
        .ok()
        .and_then(|value| parse_bool(&value))
        .unwrap_or(default)
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn env_f32(name: &str, default: f32, min: f32, max: f32) -> f32 {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && (min..=max).contains(value))
        .unwrap_or(default)
}

fn env_u32(name: &str, default: u32, min: u32, max: u32) -> u32 {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|value| (min..=max).contains(value))
        .unwrap_or(default)
}

fn env_usize(name: &str, default: usize, min: usize, max: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|value| (min..=max).contains(value))
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::parse_bool;

    #[test]
    fn parses_common_boolean_spellings() {
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_bool("YES"), Some(true));
        assert_eq!(parse_bool("1"), Some(true));
        assert_eq!(parse_bool("off"), Some(false));
        assert_eq!(parse_bool("NO"), Some(false));
        assert_eq!(parse_bool("0"), Some(false));
        assert_eq!(parse_bool("sometimes"), None);
    }
}
