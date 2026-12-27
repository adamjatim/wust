use std::process::Command;

use serde::Deserialize;

use crate::session::{DesktopSession, SessionEnv};

#[derive(Debug, Deserialize)]
struct HyprMonitor {
    #[serde(default)]
    name: String,
    width: u32,
    height: u32,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    transform: u8,
}

#[derive(Debug, Deserialize)]
struct KScreenState {
    #[serde(default)]
    outputs: Vec<KScreenOutput>,
}

#[derive(Debug, Deserialize)]
struct KScreenOutput {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    priority: Option<u32>,
    #[serde(rename = "currentModeId", default)]
    current_mode_id: Option<String>,
    #[serde(default)]
    modes: Vec<KScreenMode>,
}

#[derive(Debug, Deserialize)]
struct KScreenMode {
    id: String,
    size: KScreenSize,
}

#[derive(Debug, Deserialize)]
struct KScreenSize {
    width: u32,
    height: u32,
}

/// Primary display resolution and backend-specific monitor metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisplayInfo {
    pub primary_size: Option<(u32, u32)>,
    pub hyprland_monitors: Vec<String>,
}

/// Parses both primary display dimensions and enabled monitor names from `hyprctl monitors -j`.
pub fn parse_hyprctl_display_json(json: &str) -> DisplayInfo {
    let Ok(monitors) = serde_json::from_str::<Vec<HyprMonitor>>(json) else {
        return DisplayInfo::default();
    };
    let monitor_names = monitors
        .iter()
        .filter(|monitor| !monitor.disabled && !monitor.name.trim().is_empty())
        .map(|monitor| monitor.name.clone())
        .collect();
    let primary_size = monitors
        .iter()
        .find(|monitor| !monitor.disabled && monitor.focused)
        .or_else(|| monitors.iter().find(|monitor| !monitor.disabled))
        .and_then(|selected| {
            if selected.width == 0 || selected.height == 0 {
                return None;
            }
            if matches!(selected.transform % 4, 1 | 3) {
                Some((selected.height, selected.width))
            } else {
                Some((selected.width, selected.height))
            }
        });
    DisplayInfo {
        primary_size,
        hyprland_monitors: monitor_names,
    }
}

/// Parses enabled monitor names from `hyprctl monitors -j`.
pub fn parse_hyprctl_monitor_names_json(json: &str) -> Vec<String> {
    parse_hyprctl_display_json(json).hyprland_monitors
}

/// Parses `hyprctl monitors -j` output, preferring the focused enabled monitor
/// and swapping dimensions for 90/270-degree transforms.
pub fn parse_hyprctl_monitors_json(json: &str) -> Option<(u32, u32)> {
    parse_hyprctl_display_json(json).primary_size
}

/// Parses `kscreen-doctor -j` output, preferring the highest-priority enabled output.
pub fn parse_kscreen_doctor_json(json: &str) -> Option<(u32, u32)> {
    let state: KScreenState = serde_json::from_str(json).ok()?;
    let mut enabled: Vec<&KScreenOutput> = state
        .outputs
        .iter()
        .filter(|output| output.enabled)
        .collect();
    enabled.sort_by_key(|output| output.priority.unwrap_or(u32::MAX));

    for output in enabled {
        let mode_id = output.current_mode_id.as_deref()?;
        if let Some(mode) = output.modes.iter().find(|mode| mode.id == mode_id) {
            if mode.size.width > 0 && mode.size.height > 0 {
                return Some((mode.size.width, mode.size.height));
            }
        }
    }
    None
}

/// Parses `gdctl show` output (GNOME/Mutter), preferring the primary logical monitor
/// and swapping dimensions for 90/270-degree transforms.
pub fn parse_gdctl_show_output(stdout: &str) -> Option<(u32, u32)> {
    enum Section {
        None,
        Monitors,
        Logical,
    }

    #[derive(Default)]
    struct LogicalMonitor {
        primary: bool,
        swap: bool,
        dims: Option<(u32, u32)>,
    }

    impl LogicalMonitor {
        fn resolved(&self) -> Option<(u32, u32)> {
            let (w, h) = self.dims?;
            Some(if self.swap { (h, w) } else { (w, h) })
        }
    }

    fn parse_mode_dims(line: &str) -> Option<(u32, u32)> {
        let candidate = line
            .rsplit_once('(')
            .map(|(_, rest)| rest.trim_end_matches(')'))
            .unwrap_or(line);
        let token = candidate
            .split(|ch: char| ch.is_whitespace() || matches!(ch, '@' | '└' | '├' | '│' | '─'))
            .find(|part| part.contains('x'))?;
        let (w_str, h_str) = token.split_once('x')?;
        let (width, height) = (w_str.parse::<u32>().ok()?, h_str.parse::<u32>().ok()?);
        (width > 0 && height > 0).then_some((width, height))
    }

    let mut section = Section::None;
    let mut current = LogicalMonitor::default();
    let mut first_logical: Option<(u32, u32)> = None;
    let mut fallback_monitor: Option<(u32, u32)> = None;
    let mut expect_current_mode = false;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.starts_with("Monitors:") {
            section = Section::Monitors;
            expect_current_mode = false;
            continue;
        }
        if line.starts_with("Logical monitors:") {
            section = Section::Logical;
            expect_current_mode = false;
            continue;
        }

        match section {
            Section::Logical => {
                if line.contains("Logical monitor #") {
                    if let Some(resolved) = current.resolved() {
                        if current.primary {
                            return Some(resolved);
                        }
                        first_logical.get_or_insert(resolved);
                    }
                    current = LogicalMonitor::default();
                } else if let Some((_, value)) = line.split_once("Primary:") {
                    let v = value.trim();
                    current.primary =
                        v.eq_ignore_ascii_case("yes") || v.eq_ignore_ascii_case("true");
                } else if let Some((_, value)) = line.split_once("Transform:") {
                    let lower = value.trim().to_ascii_lowercase();
                    current.swap = lower.contains("90") || lower.contains("270");
                } else if current.dims.is_none() && line.contains('@') && line.contains('(') {
                    current.dims = parse_mode_dims(line);
                }
            }
            Section::Monitors => {
                if line.contains("Current mode") {
                    expect_current_mode = true;
                } else if expect_current_mode {
                    if let Some(dims) = parse_mode_dims(line) {
                        fallback_monitor.get_or_insert(dims);
                        expect_current_mode = false;
                    }
                }
            }
            Section::None => {}
        }
    }

    if matches!(section, Section::Logical) {
        if let Some(resolved) = current.resolved() {
            if current.primary {
                return Some(resolved);
            }
            first_logical.get_or_insert(resolved);
        }
    }

    first_logical.or(fallback_monitor)
}

/// Parses `xrandr --current` output, preferring the primary connected output's active mode.
pub fn parse_xrandr_output(stdout: &str) -> Option<(u32, u32)> {
    let mut in_connected = false;
    let mut in_primary = false;
    let mut first_active: Option<(u32, u32)> = None;

    for line in stdout.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            in_connected = line.contains(" connected");
            in_primary = in_connected && line.contains(" primary ");
            continue;
        }
        if !in_connected || !line.contains('*') {
            continue;
        }
        let resolution = line.split_whitespace().next()?;
        let (w_str, h_str) = resolution.split_once('x')?;
        let width: u32 = w_str.parse().ok()?;
        let height: u32 = h_str.parse().ok()?;
        if width == 0 || height == 0 {
            continue;
        }
        if in_primary {
            return Some((width, height));
        }
        if first_active.is_none() {
            first_active = Some((width, height));
        }
    }

    first_active
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Queries primary display dimensions (and enabled Hyprland monitor names in one call).
pub fn query_display_info(session: DesktopSession, env: &SessionEnv) -> DisplayInfo {
    let mut info = DisplayInfo::default();
    match session {
        DesktopSession::Hyprland => {
            if let Some(json) = command_stdout("hyprctl", &["monitors", "-j"]) {
                info = parse_hyprctl_display_json(&json);
                if info.primary_size.is_some() {
                    return info;
                }
            }
        }
        DesktopSession::KdePlasma => {
            if let Some(json) = command_stdout("kscreen-doctor", &["-j"]) {
                if let Some(size) = parse_kscreen_doctor_json(&json) {
                    info.primary_size = Some(size);
                    return info;
                }
            }
        }
        DesktopSession::Gnome => {
            if let Some(stdout) = command_stdout("gdctl", &["show"]) {
                if let Some(size) = parse_gdctl_show_output(&stdout) {
                    info.primary_size = Some(size);
                    return info;
                }
            }
        }
        DesktopSession::WlrootsWayland | DesktopSession::X11 => {}
    }

    if env.has_x11() {
        if let Some(stdout) = command_stdout("xrandr", &["--current"]) {
            info.primary_size = parse_xrandr_output(&stdout);
        }
    }

    info
}

/// Queries the primary display dimensions for the active Linux session.
pub fn query_primary_display_size(session: DesktopSession, env: &SessionEnv) -> Option<(u32, u32)> {
    query_display_info(session, env).primary_size
}
