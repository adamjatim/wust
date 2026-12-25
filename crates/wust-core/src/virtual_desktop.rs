use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveWallpaperMode {
    #[default]
    Global,
    PerDesktop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DesktopWallpaperAssignment {
    pub media_id: Option<String>,
    #[serde(default)]
    pub playback_position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualDesktopSettings {
    pub schema_version: u32,
    #[serde(default)]
    pub mode: LiveWallpaperMode,
    #[serde(default)]
    pub global_media_id: Option<String>,
    #[serde(default)]
    pub desktop_assignments: BTreeMap<String, DesktopWallpaperAssignment>,
}

impl Default for VirtualDesktopSettings {
    fn default() -> Self {
        Self {
            schema_version: VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION,
            mode: LiveWallpaperMode::Global,
            global_media_id: None,
            desktop_assignments: BTreeMap::new(),
        }
    }
}

impl VirtualDesktopSettings {
    pub fn set_mode(&mut self, mode: LiveWallpaperMode) {
        self.mode = mode;
    }

    pub fn set_global_media(&mut self, media_id: Option<String>) {
        self.global_media_id = media_id.filter(|id| !id.trim().is_empty());
    }

    pub fn assign_desktop(&mut self, desktop_id: impl Into<String>, media_id: Option<String>) {
        let desktop_id = desktop_id.into();
        if desktop_id.trim().is_empty() {
            return;
        }

        let media_id = media_id.filter(|id| !id.trim().is_empty());
        if media_id.is_none() {
            self.desktop_assignments.remove(&desktop_id);
            return;
        }

        self.desktop_assignments.insert(
            desktop_id,
            DesktopWallpaperAssignment {
                media_id,
                playback_position_ms: 0,
            },
        );
    }

    pub fn set_playback_position(&mut self, desktop_id: &str, position_ms: u64) -> bool {
        let Some(assignment) = self.desktop_assignments.get_mut(desktop_id) else {
            return false;
        };

        assignment.playback_position_ms = position_ms;
        true
    }

    pub fn remove_desktop(&mut self, desktop_id: &str) -> Option<DesktopWallpaperAssignment> {
        self.desktop_assignments.remove(desktop_id)
    }

    pub fn media_for_desktop(&self, desktop_id: &str) -> Option<&str> {
        match self.mode {
            LiveWallpaperMode::Global => self.global_media_id.as_deref(),
            LiveWallpaperMode::PerDesktop => self
                .desktop_assignments
                .get(desktop_id)
                .and_then(|assignment| assignment.media_id.as_deref()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_global_mode() {
        let settings = VirtualDesktopSettings::default();
        assert_eq!(settings.mode, LiveWallpaperMode::Global);
        assert!(settings.global_media_id.is_none());
        assert!(settings.desktop_assignments.is_empty());
    }

    #[test]
    fn global_mode_shares_one_media_assignment() {
        let mut settings = VirtualDesktopSettings::default();
        settings.set_global_media(Some("media-global".to_owned()));

        assert_eq!(
            settings.media_for_desktop("desktop-a"),
            Some("media-global")
        );
        assert_eq!(
            settings.media_for_desktop("desktop-b"),
            Some("media-global")
        );
    }

    #[test]
    fn per_desktop_mode_resolves_independent_assignments() {
        let mut settings = VirtualDesktopSettings::default();
        settings.set_mode(LiveWallpaperMode::PerDesktop);
        settings.assign_desktop("desktop-a", Some("media-a".to_owned()));
        settings.assign_desktop("desktop-b", Some("media-b".to_owned()));

        assert_eq!(settings.media_for_desktop("desktop-a"), Some("media-a"));
        assert_eq!(settings.media_for_desktop("desktop-b"), Some("media-b"));
        assert_eq!(settings.media_for_desktop("desktop-c"), None);
    }

    #[test]
    fn switching_modes_preserves_inactive_assignments() {
        let mut settings = VirtualDesktopSettings::default();
        settings.set_global_media(Some("global".to_owned()));
        settings.assign_desktop("desktop-a", Some("specific".to_owned()));
        settings.set_mode(LiveWallpaperMode::PerDesktop);

        assert_eq!(settings.media_for_desktop("desktop-a"), Some("specific"));

        settings.set_mode(LiveWallpaperMode::Global);
        assert_eq!(settings.media_for_desktop("desktop-a"), Some("global"));
        assert_eq!(
            settings.desktop_assignments["desktop-a"]
                .media_id
                .as_deref(),
            Some("specific")
        );
    }

    #[test]
    fn blank_ids_are_rejected_and_positions_are_stored() {
        let mut settings = VirtualDesktopSettings::default();
        settings.assign_desktop(" ", Some("media".to_owned()));
        settings.assign_desktop("desktop-a", Some(" ".to_owned()));
        settings.set_global_media(Some(" ".to_owned()));

        assert!(settings.desktop_assignments.is_empty());
        assert!(settings.global_media_id.is_none());

        settings.assign_desktop("desktop-a", Some("media-a".to_owned()));
        assert!(settings.set_playback_position("desktop-a", 42_000));
        assert_eq!(
            settings.desktop_assignments["desktop-a"].playback_position_ms,
            42_000
        );

        settings.assign_desktop("desktop-a", None);
        assert!(!settings.set_playback_position("desktop-a", 1));
    }

    #[test]
    fn settings_round_trip_json() {
        let mut settings = VirtualDesktopSettings::default();
        settings.set_mode(LiveWallpaperMode::PerDesktop);
        settings.assign_desktop("desktop-a", Some("media-a".to_owned()));

        let encoded = serde_json::to_string(&settings).unwrap();
        let decoded: VirtualDesktopSettings = serde_json::from_str(&encoded).unwrap();

        assert_eq!(decoded, settings);
    }
}
