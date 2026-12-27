pub mod gnome;
pub mod hyprland;
pub mod kde;
pub mod wlroots;
pub mod x11;

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendFailure {
    NotFound(String),
    Transient(String),
    Permanent(String),
}

impl BackendFailure {
    pub fn into_message(self) -> String {
        match self {
            Self::NotFound(msg) | Self::Transient(msg) | Self::Permanent(msg) => msg,
        }
    }

    pub fn is_transient(&self) -> bool {
        matches!(self, Self::Transient(_))
    }
}

pub fn run_argv<S: AsRef<OsStr>>(program: &str, args: &[S]) -> Result<String, BackendFailure> {
    let output = Command::new(program).args(args).output().map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            BackendFailure::NotFound(format!(
                "Required command `{program}` was not found on PATH."
            ))
        } else {
            BackendFailure::Permanent(format!("Failed to execute `{program}`: {error}"))
        }
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();

    if output.status.success() {
        return Ok(stdout);
    }

    let detail = if !stderr.is_empty() {
        stderr
    } else if !stdout.is_empty() {
        stdout
    } else {
        format!("exit status {}", output.status)
    };

    let lower = detail.to_ascii_lowercase();
    let transient = lower.contains("failed to connect")
        || lower.contains("couldn't connect")
        || lower.contains("connection refused")
        || lower.contains("no such file or directory")
        || lower.contains("serviceunknown")
        || lower.contains("namehasnoowner")
        || lower.contains("not running")
        || lower.contains("is it running");

    let message = format!("`{program}` failed: {detail}");
    if transient {
        Err(BackendFailure::Transient(message))
    } else {
        Err(BackendFailure::Permanent(message))
    }
}
