#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod platform;

#[cfg(debug_assertions)]
use std::io::Write;
#[cfg(debug_assertions)]
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CliAction {
    LaunchGui,
    Restore,
    Help,
}

fn parse_cli_args<I, S>(args: I) -> Result<CliAction, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut action = CliAction::LaunchGui;
    for arg in args {
        let value = arg.as_ref().to_string_lossy();
        match value.as_ref() {
            "--restore" => action = CliAction::Restore,
            "--help" | "-h" => return Ok(CliAction::Help),
            other => {
                return Err(format!(
                    "Unknown argument: {other}\nUsage: wust-app [--restore | --help]"
                ));
            }
        }
    }
    Ok(action)
}

fn run_restore() -> Result<(), String> {
    run_restore_in(wust_storage::default_data_dir())
}

fn run_restore_in(data_dir: std::path::PathBuf) -> Result<(), String> {
    let store = wust_storage::LibraryStore::open(data_dir)
        .map_err(|error| format!("Could not open wallpaper library: {error}"))?;
    let Some(entry) = store
        .active_static_entry()
        .map_err(|error| format!("Could not load active static wallpaper: {error}"))?
    else {
        return Ok(());
    };
    if entry.media_kind.is_animated() {
        return Err(format!(
            "Active entry '{}' is animated and cannot be restored as a static wallpaper.",
            entry.original_name
        ));
    }
    let image_path = store
        .resolve_existing_managed_file("library", &entry.image_path)
        .map_err(|error| format!("Could not resolve wallpaper path: {error}"))?;
    if !image_path.is_file() {
        return Err(format!(
            "Active wallpaper file is missing: {}",
            image_path.display()
        ));
    }

    let rendered = platform::apply_static_wallpaper_with_retry(
        &image_path,
        entry.placement,
        entry.focal_point,
        5,
        Duration::from_millis(500),
    )
    .map_err(|error| format!("Could not restore wallpaper: {error}"))?;

    eprintln!("Restored wallpaper: {}", rendered.display());
    Ok(())
}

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

fn main() -> ExitCode {
    // Load local development configuration without overriding variables supplied by the OS.
    let _ = dotenvy::dotenv();

    let action = match parse_cli_args(std::env::args_os().skip(1)) {
        Ok(action) => action,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    match action {
        CliAction::Help => {
            println!("Usage: wust-app [--restore | --help]");
            println!("  --restore  Apply the active static wallpaper from the library manifest.");
            return ExitCode::SUCCESS;
        }
        CliAction::Restore => {
            return match run_restore() {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("wust-app: {message}");
                    ExitCode::FAILURE
                }
            };
        }
        CliAction::LaunchGui => {}
    }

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

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("wust-app: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_cli_args, run_restore_in, CliAction};
    use image::{DynamicImage, ImageFormat};
    use tempfile::tempdir;
    use wust_storage::{ImportOutcome, LibraryStore};

    #[test]
    fn parses_supported_cli_flags() {
        assert_eq!(parse_cli_args::<[&str; 0], _>([]), Ok(CliAction::LaunchGui));
        assert_eq!(parse_cli_args(["--restore"]), Ok(CliAction::Restore));
        assert_eq!(parse_cli_args(["--help"]), Ok(CliAction::Help));
        assert_eq!(parse_cli_args(["-h"]), Ok(CliAction::Help));
        assert!(parse_cli_args(["--bogus"]).is_err());
    }

    #[test]
    fn restore_exits_cleanly_when_no_active_entry_is_configured() {
        let temp = tempdir().unwrap();
        assert_eq!(run_restore_in(temp.path().join("wust")), Ok(()));
    }

    #[test]
    fn restore_reports_error_when_active_image_file_is_missing() {
        let temp = tempdir().unwrap();
        let data_dir = temp.path().join("wust");
        let source = temp.path().join("wall.png");
        DynamicImage::new_rgb8(8, 8)
            .save_with_format(&source, ImageFormat::Png)
            .unwrap();

        let store = LibraryStore::open(&data_dir).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import");
        };
        assert!(store.set_active_static_entry(Some(entry.id)).unwrap());
        let managed = store
            .resolve_existing_managed_file("library", &entry.image_path)
            .unwrap();
        std::fs::remove_file(managed).unwrap();

        let err = run_restore_in(data_dir).unwrap_err();
        assert!(err.contains("missing"), "unexpected error: {err}");
    }

    #[test]
    fn restore_skips_cleared_active_entry_after_external_apply() {
        let temp = tempdir().unwrap();
        let data_dir = temp.path().join("wust");
        let source = temp.path().join("wall.png");
        DynamicImage::new_rgb8(8, 8)
            .save_with_format(&source, ImageFormat::Png)
            .unwrap();

        let store = LibraryStore::open(&data_dir).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import");
        };
        assert!(store.set_active_static_entry(Some(entry.id)).unwrap());
        assert!(store.set_active_static_entry(None).unwrap());
        let managed = store
            .resolve_existing_managed_file("library", &entry.image_path)
            .unwrap();
        std::fs::remove_file(managed).unwrap();

        assert_eq!(run_restore_in(data_dir), Ok(()));
    }
}
