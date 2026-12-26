//! Coordinates virtual-desktop notifications with the active WorkerW presentation host.
//!
//! This router manages the native presentation surface and resolves the media
//! assignment. A media renderer/player must consume each route update and attach to
//! the supplied HWND; this module deliberately does not start or own playback.

use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use thiserror::Error;
use wust_core::{LiveWallpaperMode, VirtualDesktopSettings};

use crate::{
    current_virtual_desktop, listen_virtual_desktop_events, DesktopHostError, VirtualDesktop,
    VirtualDesktopError, VirtualDesktopEvent, VirtualDesktopEventListener, WorkerWHost,
};

/// Why the active presentation route was refreshed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopRouteReason {
    Initial,
    DesktopChanged,
    SettingsChanged,
    /// Explorer destroyed the previous WorkerW hierarchy and a new host was created.
    HostRecreated,
}

/// A snapshot for the media/presentation worker to consume.
///
/// media_id is the library identifier selected by the configured policy.
/// host_handle is the active WorkerW child HWND, if a media assignment exists.
/// The router owns that HWND; consumers must not destroy it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopRouteUpdate {
    pub desktop: VirtualDesktop,
    pub mode: LiveWallpaperMode,
    pub media_id: Option<String>,
    pub host_handle: Option<usize>,
    pub generation: u64,
    pub reason: DesktopRouteReason,
}

#[derive(Debug, Error)]
pub enum DesktopRouterError {
    #[error(transparent)]
    VirtualDesktop(#[from] VirtualDesktopError),
    #[error(transparent)]
    Host(#[from] DesktopHostError),
    #[error("The Windows virtual desktop event stream has disconnected.")]
    EventStreamClosed,
}

/// Owns the virtual-desktop event subscription and the active WorkerW host.
///
/// The router polls the notification channel from its caller's worker thread.
/// On a desktop switch it resolves the destination desktop's stable GUID and
/// creates a fresh WorkerW child host. The previous host is retained in
/// `retired_hosts` until the playback consumer has stopped its renderer and
/// explicitly calls `release_retired_hosts`. This prevents destroying an HWND
/// while libmpv may still be presenting into it.
///
/// Global mode resolves the same media ID on every desktop. Per-desktop mode
/// resolves the assignment keyed by the destination desktop GUID. Playback
/// continuity is implemented by the app-level runtime, which recreates the
/// libmpv session against the destination HWND and restores its playback state.
pub struct VirtualDesktopHostRouter {
    settings: VirtualDesktopSettings,
    listener: VirtualDesktopEventListener,
    active_desktop: VirtualDesktop,
    host: Option<WorkerWHost>,
    // Previous hosts remain alive until the playback consumer has stopped using
    // their HWNDs and explicitly acknowledges the route transition.
    retired_hosts: Vec<WorkerWHost>,
    generation: u64,
    last_host_recovery_attempt: Option<Instant>,
}

impl VirtualDesktopHostRouter {
    /// Starts listening and initializes the route for the currently active desktop.
    pub fn start(settings: VirtualDesktopSettings) -> Result<Self, DesktopRouterError> {
        // Subscribe before querying the current desktop so a switch racing startup
        // is either reflected by the query or remains queued for the first poll.
        let listener = listen_virtual_desktop_events()?;
        let active_desktop = current_virtual_desktop()?;
        let media_id = settings
            .media_for_desktop(&active_desktop.id)
            .map(str::to_owned);
        let host = if media_id.is_some() {
            Some(WorkerWHost::spawn_primary_display()?)
        } else {
            None
        };

        Ok(Self {
            settings,
            listener,
            active_desktop,
            host,
            retired_hosts: Vec::new(),
            generation: 1,
            last_host_recovery_attempt: None,
        })
    }

    /// Returns the current route snapshot. The returned HWND remains owned by this router.
    pub fn current_route(&self) -> DesktopRouteUpdate {
        self.snapshot(DesktopRouteReason::Initial)
    }

    /// Replaces routing settings without discarding dormant desktop assignments.
    ///
    /// A changed media assignment creates or removes the host. A mode-only change
    /// emits an update but keeps the existing HWND because the active media is equal.
    pub fn update_settings(
        &mut self,
        settings: VirtualDesktopSettings,
    ) -> Result<Option<DesktopRouteUpdate>, DesktopRouterError> {
        let old_media = self
            .settings
            .media_for_desktop(&self.active_desktop.id)
            .map(str::to_owned);
        let new_media = settings
            .media_for_desktop(&self.active_desktop.id)
            .map(str::to_owned);
        let mode_changed = self.settings.mode != settings.mode;

        if old_media == new_media && !mode_changed {
            self.settings = settings;
            return Ok(None);
        }

        let next_host = if old_media != new_media && new_media.is_some() {
            Some(WorkerWHost::spawn_primary_display()?)
        } else {
            None
        };

        self.settings = settings;
        if old_media != new_media {
            if let Some(old_host) = self.host.take() {
                self.retired_hosts.push(old_host);
            }
            self.host = next_host;
        }
        self.generation = self.generation.saturating_add(1);
        Ok(Some(self.snapshot(DesktopRouteReason::SettingsChanged)))
    }

    /// Drains desktop notifications and refreshes the route after a switch.
    ///
    /// Call this from a bounded background worker, never from the egui update loop.
    pub fn poll(&mut self) -> Result<Option<DesktopRouteUpdate>, DesktopRouterError> {
        let mut should_refresh = false;

        loop {
            match self.listener.try_recv() {
                Ok(VirtualDesktopEvent::Changed { .. })
                | Ok(VirtualDesktopEvent::Destroyed { .. }) => should_refresh = true,
                Ok(VirtualDesktopEvent::Created { .. })
                | Ok(VirtualDesktopEvent::Renamed { .. })
                | Ok(VirtualDesktopEvent::WallpaperChanged { .. })
                | Ok(VirtualDesktopEvent::Reordered { .. }) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return Err(DesktopRouterError::EventStreamClosed);
                }
            }
        }

        if should_refresh {
            return self.refresh_active_desktop();
        }

        self.recover_invalid_host()
    }

    /// Recreates a WorkerW surface after Explorer destroys its parent hierarchy.
    ///
    /// Explorer can restart independently of Wust. In that case the old child HWND
    /// becomes invalid even though the virtual-desktop identity did not change.
    /// Keep the old host owner retired until the playback consumer has attached a
    /// replacement player and acknowledged the handoff.
    fn recover_invalid_host(&mut self) -> Result<Option<DesktopRouteUpdate>, DesktopRouterError> {
        if self
            .settings
            .media_for_desktop(&self.active_desktop.id)
            .is_none()
        {
            return Ok(None);
        }

        let host_invalid = self.host.as_ref().map_or(true, |host| !host.is_valid());
        if !host_invalid {
            return Ok(None);
        }

        // Explorer may need a short interval to recreate Progman/WorkerW after a
        // restart. Retry at a bounded cadence rather than terminating playback
        // on the first transient discovery failure.
        let now = Instant::now();
        if self
            .last_host_recovery_attempt
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(500))
        {
            return Ok(None);
        }
        self.last_host_recovery_attempt = Some(now);

        match WorkerWHost::spawn_primary_display() {
            Ok(next_host) => {
                if let Some(old_host) = self.host.take() {
                    self.retired_hosts.push(old_host);
                }
                self.host = Some(next_host);
                self.generation = self.generation.saturating_add(1);
                self.last_host_recovery_attempt = None;
                Ok(Some(self.snapshot(DesktopRouteReason::HostRecreated)))
            }
            Err(error) => {
                eprintln!("Wust: WorkerW recovery will retry after host discovery failed: {error}");
                Ok(None)
            }
        }
    }

    /// Re-queries the shell and refreshes only when the active desktop identity changed.
    pub fn refresh_active_desktop(
        &mut self,
    ) -> Result<Option<DesktopRouteUpdate>, DesktopRouterError> {
        let current = current_virtual_desktop()?;
        if current.id == self.active_desktop.id {
            return Ok(None);
        }

        let media_id = self
            .settings
            .media_for_desktop(&current.id)
            .map(str::to_owned);
        // Create the new surface before releasing the old one. If discovery fails,
        // retain the previous state and let the caller report/retry the failure.
        let next_host = if media_id.is_some() {
            Some(WorkerWHost::spawn_primary_display()?)
        } else {
            None
        };

        self.active_desktop = current;
        if let Some(old_host) = self.host.take() {
            self.retired_hosts.push(old_host);
        }
        self.host = next_host;
        self.generation = self.generation.saturating_add(1);
        Ok(Some(self.snapshot(DesktopRouteReason::DesktopChanged)))
    }

    /// Releases hosts retired by previous route changes.
    ///
    /// The playback consumer must call this only after the renderer/player has
    /// stopped and its worker thread has joined, guaranteeing that no libmpv
    /// session can still reference one of the retired HWNDs.
    pub fn release_retired_hosts(&mut self) {
        self.retired_hosts.clear();
    }

    /// Number of retired HWND owners still waiting for playback acknowledgement.
    pub fn retired_host_count(&self) -> usize {
        self.retired_hosts.len()
    }

    fn snapshot(&self, reason: DesktopRouteReason) -> DesktopRouteUpdate {
        DesktopRouteUpdate {
            desktop: self.active_desktop.clone(),
            mode: self.settings.mode,
            media_id: self
                .settings
                .media_for_desktop(&self.active_desktop.id)
                .map(str::to_owned),
            host_handle: self.host.as_ref().map(WorkerWHost::native_handle),
            generation: self.generation,
            reason,
        }
    }
}
