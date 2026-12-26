#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

#[cfg(debug_assertions)]
use std::io::Write;
#[cfg(debug_assertions)]
use std::path::PathBuf;

#[cfg(debug_assertions)]
fn initialize_development_log() -> Option<PathBuf> {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let log_directory = workspace_root.join("logs").join("dev");
    std::fs::create_dir_all(&log_directory).ok()?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let log_path = log_directory.join(format!(
        "wust-{}-{}-{:03}.log",
        now.as_secs(),
        std::process::id(),
        now.subsec_millis()
    ));

    // Share the same file with runtime diagnostics emitted by the application.
    std::env::set_var("WUST_LOG_FILE", &log_path);
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .append(true)
        .open(&log_path)
        .ok()?;
    let _ = writeln!(
        file,
        "{}.{:03}Z [application] development session started; pid={}",
        now.as_secs(),
        now.subsec_millis(),
        std::process::id()
    );
    Some(log_path)
}

#[cfg(debug_assertions)]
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
    // Load local development configuration without overriding variables supplied by the OS.
    let _ = dotenvy::dotenv();

    #[cfg(debug_assertions)]
    if let Some(path) = initialize_development_log() {
        append_application_log(&format!("log_file={}", path.display()));
        eprintln!("Wust development log: {}", path.display());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 800.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("Wust"),
        ..Default::default()
    };

    #[cfg(debug_assertions)]
    append_application_log("launching native application");

    let result = eframe::run_native(
        "Wust",
        options,
        Box::new(|creation_context| {
            Ok(Box::new(app::WustApp::from_creation_context(
                creation_context,
            )))
        }),
    );

    #[cfg(debug_assertions)]
    match &result {
        Ok(()) => append_application_log("application exited normally"),
        Err(error) => append_application_log(&format!("application exited with error: {error}")),
    }

    result
}
