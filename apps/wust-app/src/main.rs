#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;

use std::io::Write;
use std::path::PathBuf;

use config::AppConfig;

fn initialize_session_log(config: &AppConfig) -> Option<PathBuf> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let explicit_path = config.log_file.is_some();
    let log_path = config.log_file.clone().unwrap_or_else(|| {
        config.log_dir.join(format!(
            "wust-{}-{}-{:03}.log",
            now.as_secs(),
            std::process::id(),
            now.subsec_millis()
        ))
    });

    if let Some(parent) = log_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).ok()?;
    }

    let mut options = std::fs::OpenOptions::new();
    options.append(true);
    if explicit_path {
        options.create(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(&log_path).ok()?;

    // Share one configured session log with live-wallpaper diagnostics.
    std::env::set_var("WUST_LOG_FILE", &log_path);
    let _ = writeln!(
        file,
        "{}.{:03}Z [application] session started; pid={}; version={}",
        now.as_secs(),
        now.subsec_millis(),
        std::process::id(),
        env!("CARGO_PKG_VERSION")
    );
    Some(log_path)
}

fn append_application_log(message: &str) {
    let Some(path) = std::env::var_os("WUST_LOG_FILE").map(PathBuf::from) else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(path) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let _ = writeln!(
            file,
            "{}.{:03}Z [application] {}",
            now.as_secs(),
            now.subsec_millis(),
            message
        );
    }
}

fn main() -> eframe::Result<()> {
    // Explicit process environment takes precedence over values in the project .env file.
    let _ = dotenvy::dotenv();
    let config = AppConfig::from_env();

    // Make the resolved defaults visible to the platform/storage crates that
    // read process environment directly. Explicit OS/.env values are preserved.
    if std::env::var_os("WUST_DATA_DIR")
        .filter(|value| !value.is_empty())
        .is_none()
    {
        std::env::set_var("WUST_DATA_DIR", &config.data_dir);
    }
    if std::env::var_os("WUST_CACHE_DIR")
        .filter(|value| !value.is_empty())
        .is_none()
    {
        std::env::set_var("WUST_CACHE_DIR", &config.cache_dir);
    }

    if let Some(path) = initialize_session_log(&config) {
        append_application_log(&format!("log_file={}", path.display()));
        #[cfg(debug_assertions)]
        eprintln!("Wust development log: {}", path.display());
    }

    let window_width = config.window_width.max(config.min_window_width);
    let window_height = config.window_height.max(config.min_window_height);
    let version = env!("CARGO_PKG_VERSION");
    let title = format!("Wust v{version}");
    let app_config = config.clone();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([window_width, window_height])
            .with_min_inner_size([config.min_window_width, config.min_window_height])
            .with_title(&title),
        ..Default::default()
    };

    append_application_log("launching native application");

    let result = eframe::run_native(
        &title,
        options,
        Box::new(move |creation_context| {
            Ok(Box::new(app::WustApp::from_creation_context(
                creation_context,
                app_config.clone(),
            )))
        }),
    );

    match &result {
        Ok(()) => append_application_log("application exited normally"),
        Err(error) => append_application_log(&format!("application exited with error: {error}")),
    }

    result
}
