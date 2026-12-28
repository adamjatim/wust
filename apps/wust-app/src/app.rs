use std::collections::{HashMap, HashSet, VecDeque};
#[cfg(windows)]
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;
use wust_core::{load_image, FocalPoint, ImageInfo, WallpaperPlacement};
#[cfg(windows)]
use wust_core::{LiveWallpaperMode, VirtualDesktopSettings};
use wust_storage::{ImportOutcome, LibraryEntry, LibraryStore};

#[cfg(windows)]
use wust_media::{
    PlaybackCommand, PlaybackConfig, PlaybackController, PlaybackEvent, PresentationTarget,
    VideoLayout,
};
#[cfg(windows)]
use wust_platform_windows::VirtualDesktopHostRouter;

struct PendingApply {
    receiver: Receiver<Result<PathBuf, String>>,
    entry: Option<LibraryEntry>,
}

fn sync_active_static_entry(
    store: &LibraryStore,
    entry: Option<&LibraryEntry>,
) -> Result<bool, wust_storage::StorageError> {
    store.set_active_static_entry(entry.map(|item| item.id))
}

#[cfg(windows)]
fn append_live_diagnostic(component: &str, message: &str) {
    let path = std::env::var_os("WUST_LOG_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let root = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            root.join("Wust").join("logs").join("live-wallpaper.log")
        });

    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    else {
        return;
    };
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let _ = writeln!(
        file,
        "{}.{:03}Z [{}] {}",
        elapsed.as_secs(),
        elapsed.subsec_millis(),
        component,
        message
    );
}

#[cfg(windows)]
struct LiveWallpaperRuntime {
    commands: std::sync::mpsc::Sender<PlaybackCommand>,
    events: Receiver<PlaybackEvent>,
    worker: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
fn spawn_live_player(
    host_handle: usize,
    media_path: &PathBuf,
    video_layout: VideoLayout,
) -> Result<PlaybackController, String> {
    let library_path = std::env::var_os("WUST_LIBMPV_PATH").map(PathBuf::from);
    let mut player = PlaybackController::spawn(PlaybackConfig {
        library_path,
        target: PresentationTarget::NativeWindow(host_handle),
        muted: true,
        looping: true,
        video_layout,
    })
    .map_err(|error| format!("Could not start libmpv: {error}"))?;

    if let Err(error) = player.send(PlaybackCommand::Load(media_path.clone())) {
        player.shutdown();
        return Err(format!("Could not load media: {error}"));
    }

    Ok(player)
}

#[cfg(windows)]
fn capture_live_position(
    player: &PlaybackController,
    current_position: &mut f64,
    event_sender: &std::sync::mpsc::Sender<PlaybackEvent>,
    request_id: u64,
) {
    if player
        .send(PlaybackCommand::QueryPosition { request_id })
        .is_err()
    {
        return;
    }

    // The worker services commands every 20 ms; 150 ms leaves scheduling
    // headroom without adding a half-second stall to a desktop transition.
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(150);
    while std::time::Instant::now() < deadline {
        match player.try_recv() {
            Ok(PlaybackEvent::PositionQueried {
                request_id: response_id,
                seconds,
            }) if response_id == request_id => {
                *current_position = seconds;
                let _ = event_sender.send(PlaybackEvent::PositionChanged { seconds });
                return;
            }
            Ok(PlaybackEvent::PositionQueried { .. }) => {}
            Ok(event) => {
                let _ = event_sender.send(event);
            }
            Err(TryRecvError::Empty) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(TryRecvError::Disconnected) => return,
        }
    }
}

#[cfg(windows)]
impl LiveWallpaperRuntime {
    fn spawn(media_path: PathBuf, video_layout: VideoLayout) -> Result<Self, String> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();

        let worker = std::thread::Builder::new()
            .name("wust-live-wallpaper".to_owned())
            .spawn(move || {
                // The UI currently selects one media file, so route it in Global
                // mode. The router still owns desktop detection and host lifecycle;
                // per-desktop media resolution can be connected when assignments
                // are exposed by the library UI.
                let mut settings = VirtualDesktopSettings::default();
                settings.set_mode(LiveWallpaperMode::Global);
                settings.set_global_media(Some("active-live-media".to_owned()));

                let mut router = match VirtualDesktopHostRouter::start(settings) {
                    Ok(router) => router,
                    Err(error) => {
                        let _ = event_sender.send(PlaybackEvent::Error {
                            operation: "initialize virtual desktop routing".to_owned(),
                            message: error.to_string(),
                        });
                        let _ = event_sender.send(PlaybackEvent::ShutdownComplete);
                        return;
                    }
                };

                let initial_route = router.current_route();
                let Some(initial_hwnd) = initial_route.host_handle else {
                    let _ = event_sender.send(PlaybackEvent::Error {
                        operation: "initialize desktop route".to_owned(),
                        message: "The active desktop has no video presentation host.".to_owned(),
                    });
                    let _ = event_sender.send(PlaybackEvent::ShutdownComplete);
                    return;
                };

                let mut current_media_path = media_path;
                let mut current_video_layout = video_layout;
                let mut player = match spawn_live_player(
                    initial_hwnd,
                    &current_media_path,
                    current_video_layout,
                ) {
                    Ok(player) => Some(player),
                    Err(message) => {
                        let _ = event_sender.send(PlaybackEvent::Error {
                            operation: "start playback worker".to_owned(),
                            message,
                        });
                        router.release_retired_hosts();
                        let _ = event_sender.send(PlaybackEvent::ShutdownComplete);
                        return;
                    }
                };

                let mut paused = false;
                let mut playback_position = 0.0_f64;
                let mut restore_after_load: Option<(f64, bool)> = None;
                let mut pending_transition_timing: Option<(std::time::Instant, u64, u64)> = None;
                let mut retired_player: Option<PlaybackController> = None;
                let mut position_query_id = 0_u64;
                let mut shutting_down = false;

                while !shutting_down {
                    match command_receiver.recv_timeout(std::time::Duration::from_millis(25)) {
                        Ok(PlaybackCommand::Shutdown)
                        | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            shutting_down = true;
                        }
                        Ok(PlaybackCommand::Load(path)) => {
                            current_media_path = path.clone();
                            playback_position = 0.0;
                            paused = false;
                            restore_after_load = None;
                            if let Some(player) = player.as_ref() {
                                if let Err(error) = player.send(PlaybackCommand::Load(path)) {
                                    let _ = event_sender.send(PlaybackEvent::Error {
                                        operation: "load media".to_owned(),
                                        message: error.to_string(),
                                    });
                                }
                            }
                        }
                        Ok(command @ PlaybackCommand::Pause) => {
                            paused = true;
                            if let Some(player) = player.as_ref() {
                                let _ = player.send(command);
                            }
                        }
                        Ok(command @ PlaybackCommand::Resume)
                        | Ok(command @ PlaybackCommand::Play) => {
                            paused = false;
                            if let Some(player) = player.as_ref() {
                                let _ = player.send(command);
                            }
                        }
                        Ok(command @ PlaybackCommand::SeekSeconds(position)) => {
                            playback_position = position;
                            if let Some(player) = player.as_ref() {
                                let _ = player.send(command);
                            }
                        }
                        Ok(PlaybackCommand::Stop) => {
                            pending_transition_timing = None;
                            if let Some(mut old_player) = retired_player.take() {
                                old_player.shutdown();
                                router.release_retired_hosts();
                            }
                            if let Some(player) = player.as_ref() {
                                let _ = player.send(PlaybackCommand::Stop);
                            }
                        }
                        Ok(PlaybackCommand::SetVideoLayout(layout)) => {
                            current_video_layout = layout;
                            if let Some(player) = player.as_ref() {
                                if let Err(error) =
                                    player.send(PlaybackCommand::SetVideoLayout(layout))
                                {
                                    let _ = event_sender.send(PlaybackEvent::Error {
                                        operation: "update video layout".to_owned(),
                                        message: error.to_string(),
                                    });
                                }
                            }
                        }
                        Ok(command) => {
                            if let Some(player) = player.as_ref() {
                                if let Err(error) = player.send(command) {
                                    let _ = event_sender.send(PlaybackEvent::Error {
                                        operation: "send playback command".to_owned(),
                                        message: error.to_string(),
                                    });
                                }
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    }

                    if shutting_down {
                        break;
                    }

                    match router.poll() {
                        Ok(Some(route)) => {
                            append_live_diagnostic(
                                "desktop-route",
                                &format!(
                                    "reason={:?} desktop={} generation={} host={:?}",
                                    route.reason,
                                    route.desktop.id,
                                    route.generation,
                                    route.host_handle
                                ),
                            );
                            // Snapshot the active session before changing ownership.
                            if let Some(old_player) = player.as_ref() {
                                position_query_id = position_query_id.wrapping_add(1);
                                capture_live_position(
                                    old_player,
                                    &mut playback_position,
                                    &event_sender,
                                    position_query_id,
                                );
                            }

                            // If another desktop switch arrives before the previous
                            // destination is ready, both the current and retired
                            // players now target HWNDs in the router's retired set.
                            // Stop both before releasing that set; never destroy the
                            // current player's HWND while its worker is still alive.
                            let mut pre_spawn_teardown_ms = 0_u64;
                            if retired_player.is_some() {
                                let teardown_started = std::time::Instant::now();
                                if let Some(mut interrupted_player) = player.take() {
                                    interrupted_player.shutdown();
                                }
                                if let Some(mut previous_retired) = retired_player.take() {
                                    previous_retired.shutdown();
                                }
                                router.release_retired_hosts();
                                pre_spawn_teardown_ms =
                                    teardown_started.elapsed().as_millis() as u64;
                            }
                            let player_spawn_started = std::time::Instant::now();
                            if route.media_id.is_some() {
                                if let Some(hwnd) = route.host_handle {
                                    match spawn_live_player(
                                        hwnd,
                                        &current_media_path,
                                        current_video_layout,
                                    ) {
                                        Ok(new_player) => {
                                            retired_player = player.take();
                                            player = Some(new_player);
                                            restore_after_load = Some((playback_position, paused));
                                        }
                                        Err(message) => {
                                            if let Some(mut old_player) = player.take() {
                                                old_player.shutdown();
                                            }
                                            if let Some(mut old_player) = retired_player.take() {
                                                old_player.shutdown();
                                            }
                                            router.release_retired_hosts();
                                            let _ = event_sender.send(PlaybackEvent::Error {
                                                operation: "reattach video to desktop".to_owned(),
                                                message,
                                            });
                                            restore_after_load = None;
                                        }
                                    }
                                } else {
                                    if let Some(mut old_player) = player.take() {
                                        old_player.shutdown();
                                    }
                                    if let Some(mut old_player) = retired_player.take() {
                                        old_player.shutdown();
                                    }
                                    router.release_retired_hosts();
                                    let _ = event_sender.send(PlaybackEvent::Error {
                                        operation: "reattach video to desktop".to_owned(),
                                        message:
                                            "The destination desktop has no presentation host."
                                                .to_owned(),
                                    });
                                    restore_after_load = None;
                                }
                            } else {
                                if let Some(mut old_player) = player.take() {
                                    old_player.shutdown();
                                }
                                restore_after_load = None;
                            }
                            let spawn_ms = player_spawn_started.elapsed().as_millis() as u64;
                            if player.is_some() {
                                pending_transition_timing = Some((
                                    std::time::Instant::now(),
                                    spawn_ms,
                                    pre_spawn_teardown_ms,
                                ));
                            } else {
                                router.release_retired_hosts();
                                pending_transition_timing = None;
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            let _ = event_sender.send(PlaybackEvent::Error {
                                operation: "monitor virtual desktop".to_owned(),
                                message: error.to_string(),
                            });
                            shutting_down = true;
                        }
                    }

                    if let Some(active_player) = player.as_ref() {
                        loop {
                            match active_player.try_recv() {
                                Ok(PlaybackEvent::FileLoaded) => {
                                    if let Some((position, should_pause)) =
                                        restore_after_load.take()
                                    {
                                        if position > 0.0 {
                                            let _ = active_player
                                                .send(PlaybackCommand::SeekSeconds(position));
                                        }
                                        if should_pause {
                                            let _ = active_player.send(PlaybackCommand::Pause);
                                        }
                                    }
                                    if event_sender.send(PlaybackEvent::FileLoaded).is_err() {
                                        shutting_down = true;
                                        break;
                                    }
                                }
                                Ok(PlaybackEvent::PositionChanged { seconds }) => {
                                    playback_position = seconds;
                                    if event_sender
                                        .send(PlaybackEvent::PositionChanged { seconds })
                                        .is_err()
                                    {
                                        shutting_down = true;
                                        break;
                                    }
                                }
                                Ok(PlaybackEvent::PlaybackRestarted) => {
                                    if event_sender.send(PlaybackEvent::PlaybackRestarted).is_err()
                                    {
                                        shutting_down = true;
                                        break;
                                    }
                                    if let Some((started, spawn_ms, pre_spawn_teardown_ms)) =
                                        pending_transition_timing.take()
                                    {
                                        let first_frame_ms = started.elapsed().as_millis() as u64;
                                        let teardown_started = std::time::Instant::now();
                                        if let Some(mut old_player) = retired_player.take() {
                                            old_player.shutdown();
                                            router.release_retired_hosts();
                                        }
                                        let teardown_ms = pre_spawn_teardown_ms
                                            + teardown_started.elapsed().as_millis() as u64;
                                        let _ = event_sender.send(
                                            PlaybackEvent::DesktopTransitionTiming {
                                                teardown_ms,
                                                spawn_ms,
                                                first_frame_ms,
                                            },
                                        );
                                    }
                                }
                                Ok(PlaybackEvent::ShutdownComplete) => {
                                    shutting_down = true;
                                    break;
                                }
                                Ok(event) => {
                                    if matches!(&event, PlaybackEvent::Error { .. })
                                        && pending_transition_timing.is_some()
                                    {
                                        pending_transition_timing = None;
                                        if let Some(mut old_player) = retired_player.take() {
                                            old_player.shutdown();
                                            router.release_retired_hosts();
                                        }
                                    }
                                    if event_sender.send(event).is_err() {
                                        shutting_down = true;
                                        break;
                                    }
                                }
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => {
                                    shutting_down = true;
                                    break;
                                }
                            }
                        }
                    }
                }

                // The renderer must be fully stopped before any HWND it could
                // reference is destroyed. Retired and active hosts are released
                // only after PlaybackController::shutdown has joined libmpv.
                if let Some(mut active_player) = player.take() {
                    active_player.shutdown();
                }
                if let Some(mut old_player) = retired_player.take() {
                    old_player.shutdown();
                }
                router.release_retired_hosts();
                drop(router);
                let _ = event_sender.send(PlaybackEvent::ShutdownComplete);
            })
            .map_err(|error| format!("Could not start live wallpaper worker: {error}"))?;

        Ok(Self {
            commands: command_sender,
            events: event_receiver,
            worker: Some(worker),
        })
    }

    fn send(&self, command: PlaybackCommand) -> Result<(), String> {
        append_live_diagnostic("command", &format!("{command:?}"));
        self.commands
            .send(command)
            .map_err(|_| "The live wallpaper worker has stopped.".to_owned())
    }

    fn try_recv(&self) -> Result<PlaybackEvent, TryRecvError> {
        self.events.try_recv()
    }

    fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.commands.send(PlaybackCommand::Shutdown);
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
impl Drop for LiveWallpaperRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

const MAX_CACHED_THUMBNAILS: usize = 256;

struct PendingThumbnailLoad {
    receiver: Receiver<Result<image::RgbaImage, String>>,
    thumbnail_path: PathBuf,
}

struct PendingImageLoad {
    receiver: Receiver<Result<wust_core::LoadedImage, String>>,
    path: PathBuf,
    entry: Option<LibraryEntry>,
}

pub struct WustApp {
    selected_path: Option<PathBuf>,
    image_info: Option<ImageInfo>,
    preview: Option<egui::TextureHandle>,
    placement: WallpaperPlacement,
    focal_x: f32,
    focal_y: f32,
    crop_zoom: f32,
    crop_drag_last: Option<egui::Pos2>,
    status: String,
    library: Option<LibraryStore>,
    library_initialized: bool,
    library_entries: Vec<LibraryEntry>,
    thumbnail_cache: HashMap<PathBuf, Option<egui::TextureHandle>>,
    pending_thumbnails: VecDeque<PendingThumbnailLoad>,
    thumbnail_requests: VecDeque<LibraryEntry>,
    requested_thumbnails: HashSet<PathBuf>,
    thumbnail_order: VecDeque<PathBuf>,
    selected_entry: Option<LibraryEntry>,
    confirm_remove: bool,
    missing_image_ids: HashSet<String>,
    missing_thumbnail_ids: HashSet<String>,
    search_query: String,
    theme_preference: String,
    active_page: AppPage,
    pending_image: Option<PendingImageLoad>,
    pending_apply: Option<PendingApply>,
    pending_display_size: Option<Receiver<Option<(u32, u32)>>>,
    cached_display_size: (u32, u32),
    live_media_path: Option<PathBuf>,
    live_status: String,
    #[cfg(windows)]
    live_wallpaper: Option<LiveWallpaperRuntime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppPage {
    Wallpaper,
    Library,
    Settings,
}

impl Default for WustApp {
    fn default() -> Self {
        Self {
            selected_path: None,
            image_info: None,
            preview: None,
            placement: WallpaperPlacement::default(),
            focal_x: 0.5,
            focal_y: 0.5,
            crop_zoom: 1.0,
            crop_drag_last: None,
            status: String::new(),
            library: None,
            library_initialized: false,
            library_entries: Vec::new(),
            thumbnail_cache: HashMap::new(),
            pending_thumbnails: VecDeque::new(),
            thumbnail_requests: VecDeque::new(),
            requested_thumbnails: HashSet::new(),
            thumbnail_order: VecDeque::new(),
            selected_entry: None,
            confirm_remove: false,
            missing_image_ids: HashSet::new(),
            missing_thumbnail_ids: HashSet::new(),
            search_query: String::new(),
            theme_preference: "system".to_owned(),
            active_page: AppPage::Wallpaper,
            pending_image: None,
            pending_apply: None,
            pending_display_size: None,
            cached_display_size: (1920, 1080),
            live_media_path: None,
            live_status: "Choose animated media from the Library.".to_owned(),
            #[cfg(windows)]
            live_wallpaper: None,
        }
    }
}

impl WustApp {
    pub fn from_creation_context(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        if let Some(storage) = cc.storage {
            if let Some(preference) = storage.get_string("wust.theme_preference") {
                if matches!(preference.as_str(), "system" | "light" | "dark") {
                    app.theme_preference = preference;
                }
            }
        }
        app
    }

    #[cfg(windows)]
    fn apply_live_wallpaper(&mut self) {
        let Some(path) = self.live_media_path.clone() else {
            self.live_status = "Choose an animated item from the Library first.".to_owned();
            return;
        };
        // A video poster is retained as a derived Library asset, but it must
        // never be applied through SPI_SETDESKWALLPAPER. That API changes the
        // user's persistent Windows wallpaper and races the live WorkerW host.
        // Until the poster has its own surface inside WorkerW, keep the native
        // wallpaper untouched while libmpv initializes.
        append_live_diagnostic(
            "poster",
            "not_applied_to_system_wallpaper; waiting_for_libmpv_first_frame",
        );

        let video_layout = self.video_layout();
        append_live_diagnostic("apply", &format!("media={}", path.display()));

        if let Some(runtime) = self.live_wallpaper.as_ref() {
            if runtime.send(PlaybackCommand::Load(path.clone())).is_ok()
                && runtime
                    .send(PlaybackCommand::SetVideoLayout(video_layout))
                    .is_ok()
            {
                self.live_status = format!("Loading: {}", path.display());
                return;
            }
        }

        self.live_wallpaper.take();
        match LiveWallpaperRuntime::spawn(path.clone(), video_layout) {
            Ok(runtime) => {
                self.live_wallpaper = Some(runtime);
                self.live_status = format!("Starting live wallpaper: {}", path.display());
            }
            Err(error) => self.live_status = format!("Could not start live wallpaper: {error}"),
        }
    }

    #[cfg(windows)]
    fn video_layout(&self) -> VideoLayout {
        match self.placement {
            WallpaperPlacement::Fill => {
                let zoom = self.crop_zoom.clamp(1.0, 4.0) as f64;
                VideoLayout {
                    zoom: zoom.log2(),
                    align_x: (self.focal_x as f64 * 2.0 - 1.0).clamp(-1.0, 1.0),
                    align_y: (self.focal_y as f64 * 2.0 - 1.0).clamp(-1.0, 1.0),
                    panscan: 1.0,
                    keep_aspect: true,
                    unscaled: false,
                }
            }
            WallpaperPlacement::Fit => VideoLayout::default(),
            WallpaperPlacement::Stretch => VideoLayout {
                keep_aspect: false,
                ..VideoLayout::default()
            },
            WallpaperPlacement::Center => VideoLayout {
                unscaled: true,
                ..VideoLayout::default()
            },
        }
    }

    #[cfg(not(windows))]
    fn apply_live_wallpaper(&mut self) {
        self.live_status =
            "Live wallpaper playback is currently supported on Windows only.".to_owned();
    }

    #[cfg(windows)]
    fn send_live_command(&mut self, command: PlaybackCommand, status: &str) {
        match self.live_wallpaper.as_ref() {
            Some(runtime) => match runtime.send(command) {
                Ok(()) => self.live_status = status.to_owned(),
                Err(error) => self.live_status = error,
            },
            None => self.live_status = "No live wallpaper is running.".to_owned(),
        }
    }

    #[cfg(windows)]
    fn stop_live_wallpaper(&mut self) {
        if let Some(runtime) = self.live_wallpaper.as_ref() {
            match runtime.send(PlaybackCommand::Shutdown) {
                Ok(()) => self.live_status = "Stopping live wallpaper…".to_owned(),
                Err(error) => self.live_status = error,
            }
        } else {
            self.live_status = "No live wallpaper is running.".to_owned();
        }
    }

    #[cfg(windows)]
    fn poll_live_wallpaper(&mut self, context: &egui::Context) {
        let Some(runtime) = self.live_wallpaper.as_ref() else {
            return;
        };

        let mut completed = false;
        let mut had_error = false;
        loop {
            let event_result = runtime.try_recv();
            if let Ok(event) = &event_result {
                append_live_diagnostic("playback-event", &format!("{event:?}"));
            }
            match event_result {
                Ok(PlaybackEvent::EngineReady {
                    api_major,
                    api_minor,
                }) => {
                    self.live_status =
                        format!("Player ready (libmpv API {api_major}.{api_minor}).");
                }
                Ok(PlaybackEvent::StartFile) => {
                    self.live_status = "Opening media…".to_owned();
                }
                Ok(PlaybackEvent::FileLoaded) => {
                    self.live_status = "Live wallpaper is loaded.".to_owned();
                }
                Ok(PlaybackEvent::VideoReconfigured) => {
                    self.live_status = "Video surface configured.".to_owned();
                }
                Ok(PlaybackEvent::PlaybackRestarted) => {
                    self.live_status = "Live wallpaper is playing.".to_owned();
                }
                Ok(PlaybackEvent::PositionChanged { seconds }) => {
                    self.live_status = format!("Playback position: {seconds:.1}s");
                }
                Ok(PlaybackEvent::PositionQueried { .. }) => {}
                Ok(PlaybackEvent::DesktopTransitionTiming {
                    teardown_ms,
                    spawn_ms,
                    first_frame_ms,
                }) => {
                    self.live_status = format!(
                        "Desktop switch · teardown {teardown_ms} ms · player spawn {spawn_ms} ms · first frame {first_frame_ms} ms"
                    );
                }
                Ok(PlaybackEvent::EndFile) => {
                    self.live_status = "Media reached the end.".to_owned();
                }
                Ok(PlaybackEvent::Error { operation, message }) => {
                    had_error = true;
                    self.live_status = format!("{operation}: {message}");
                }
                Ok(PlaybackEvent::ShutdownComplete) => {
                    completed = true;
                    if !had_error {
                        self.live_status = "Live wallpaper stopped.".to_owned();
                    }
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    completed = true;
                    self.live_status = "Live wallpaper worker disconnected.".to_owned();
                    break;
                }
            }
        }

        if completed {
            self.live_wallpaper.take();
        } else {
            context.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn apply_theme_preference(&self, context: &egui::Context) {
        let preference = match self.theme_preference.as_str() {
            "light" => egui::ThemePreference::Light,
            "dark" => egui::ThemePreference::Dark,
            _ => egui::ThemePreference::System,
        };
        context.set_theme(preference);
    }

    fn refresh_integrity_status(&mut self) {
        self.missing_image_ids.clear();
        self.missing_thumbnail_ids.clear();
        let Some(store) = self.library.as_ref() else {
            return;
        };
        for entry in &self.library_entries {
            let image_exists = store
                .resolve_existing_managed_file("library", &entry.image_path)
                .is_ok_and(|path| path.is_file());
            let thumbnail_exists = store
                .resolve_existing_managed_file("thumbnails", &entry.thumbnail_path)
                .is_ok_and(|path| path.is_file());
            if !image_exists {
                self.missing_image_ids.insert(entry.id.to_string());
            }
            if !thumbnail_exists {
                self.missing_thumbnail_ids.insert(entry.id.to_string());
            }
        }
    }

    fn initialize_library(&mut self) {
        self.library_initialized = true;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(crate::platform::primary_display_size());
        });
        self.pending_display_size = Some(receiver);
        match LibraryStore::open(wust_storage::default_data_dir()) {
            Ok(store) => {
                self.library = Some(store);
                self.refresh_library();
            }
            Err(error) => self.status = format!("Could not open wallpaper library: {error}"),
        }
    }

    fn poll_pending_display_size(&mut self, context: &egui::Context) {
        let Some(receiver) = self.pending_display_size.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Some(size)) => self.cached_display_size = size,
            Ok(None) | Err(TryRecvError::Disconnected) => {}
            Err(TryRecvError::Empty) => {
                self.pending_display_size = Some(receiver);
                context.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }

    fn refresh_library(&mut self) {
        let Some(store) = self.library.as_ref() else {
            return;
        };
        match store.load_manifest() {
            Ok(manifest) => {
                self.library_entries = manifest.entries;
                self.thumbnail_cache.clear();
                self.thumbnail_order.clear();
                self.thumbnail_requests.clear();
                self.requested_thumbnails = self
                    .pending_thumbnails
                    .iter()
                    .map(|pending| pending.thumbnail_path.clone())
                    .collect();
                self.refresh_integrity_status();
            }
            Err(error) => self.status = format!("Could not read wallpaper library: {error}"),
        }
    }

    fn load_missing_thumbnails(&mut self, context: &egui::Context) {
        let mut waiting = VecDeque::new();
        while let Some(pending) = self.pending_thumbnails.pop_front() {
            match pending.receiver.try_recv() {
                Ok(Ok(rgba)) => {
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let texture = context.load_texture(
                        format!("library-thumbnail-{}", pending.thumbnail_path.display()),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumbnail_cache
                        .insert(pending.thumbnail_path.clone(), Some(texture));
                    self.thumbnail_order
                        .push_back(pending.thumbnail_path.clone());
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    self.thumbnail_cache
                        .insert(pending.thumbnail_path.clone(), None);
                    self.thumbnail_order
                        .push_back(pending.thumbnail_path.clone());
                }
                Err(TryRecvError::Empty) => waiting.push_back(pending),
            }
        }
        self.pending_thumbnails = waiting;

        while self.thumbnail_cache.len() > MAX_CACHED_THUMBNAILS {
            let Some(evicted_path) = self.thumbnail_order.pop_front() else {
                break;
            };
            self.thumbnail_cache.remove(&evicted_path);
            self.requested_thumbnails.remove(&evicted_path);
        }

        while self.pending_thumbnails.len() < 2 {
            let Some(entry) = self.thumbnail_requests.pop_front() else {
                break;
            };
            let Some(store) = self.library.clone() else {
                break;
            };
            let thumbnail_path = entry.thumbnail_path.clone();
            let worker_path = thumbnail_path.clone();
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let result = store
                    .resolve_existing_managed_file("thumbnails", &worker_path)
                    .map_err(|error| error.to_string())
                    .and_then(|path| decode_thumbnail(&path));
                let _ = sender.send(result);
            });
            self.pending_thumbnails.push_back(PendingThumbnailLoad {
                receiver,
                thumbnail_path,
            });
        }

        if !self.thumbnail_requests.is_empty() || !self.pending_thumbnails.is_empty() {
            context.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn import_to_library(&mut self, context: &egui::Context) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "Wallpaper media",
                &[
                    "png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "mkv", "webm", "mov", "avi",
                    "m4v",
                ],
            )
            .pick_files()
        else {
            return;
        };
        if !self.library_initialized {
            self.initialize_library();
        }
        let Some(store) = self.library.as_ref() else {
            return;
        };
        let results = store.import_media_files(&paths);
        let mut imported = 0usize;
        let mut duplicates = 0usize;
        let mut failures = Vec::new();
        for (path, result) in paths.iter().zip(results) {
            match result {
                Ok(ImportOutcome::Imported(_)) => imported += 1,
                Ok(ImportOutcome::Duplicate { .. }) => duplicates += 1,
                Err(error) => failures.push(format!("{}: {error}", path.display())),
            }
        }
        self.refresh_library();
        self.status = format!(
            "Import complete · {imported} imported · {duplicates} duplicate · {} failed",
            failures.len()
        );
        if !failures.is_empty() {
            self.status
                .push_str(&format!(" · {}", failures.join(" | ")));
        }
        if imported > 0 {
            context.request_repaint();
        }
    }

    fn start_image_load(&mut self, path: PathBuf, entry: Option<LibraryEntry>) {
        let worker_path = path.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = load_image(&worker_path)
                .map(|mut loaded| {
                    loaded.image = loaded.image.thumbnail(1280, 1280);
                    loaded
                })
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.pending_image = Some(PendingImageLoad {
            receiver,
            path,
            entry,
        });
        self.status = "Loading wallpaper preview…".to_owned();
    }

    fn poll_pending_image(&mut self, context: &egui::Context) {
        let Some(pending) = self.pending_image.take() else {
            return;
        };
        let PendingImageLoad {
            receiver,
            path,
            entry,
        } = pending;
        match receiver.try_recv() {
            Ok(Ok(loaded)) => {
                let preview_image = loaded.image.to_rgba8();
                let size = [
                    preview_image.width() as usize,
                    preview_image.height() as usize,
                ];
                let color_image =
                    egui::ColorImage::from_rgba_unmultiplied(size, preview_image.as_raw());
                self.preview = Some(context.load_texture(
                    "wallpaper-preview",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
                self.selected_path = Some(path);
                self.selected_entry = entry.clone();
                if let Some(entry) = entry {
                    self.placement = entry.placement;
                    self.focal_x = entry.focal_point.x;
                    self.focal_y = entry.focal_point.y;
                    self.crop_zoom = entry.focal_point.zoom;
                    self.status = format!("Selected from library · {}", entry.original_name);
                } else {
                    self.status = format!(
                        "Image ready · {} × {} · {}",
                        loaded.info.width, loaded.info.height, loaded.info.format
                    );
                }
                self.image_info = Some(loaded.info);
            }
            Ok(Err(error)) => {
                self.status = format!("Could not load selected image: {error}");
            }
            Err(TryRecvError::Empty) => {
                self.pending_image = Some(PendingImageLoad {
                    receiver,
                    path,
                    entry,
                });
                context.request_repaint_after(std::time::Duration::from_millis(30));
            }
            Err(TryRecvError::Disconnected) => {
                self.status = "Image loading worker stopped unexpectedly.".to_owned();
            }
        }
    }

    fn select_library_entry(&mut self, entry: &LibraryEntry, context: &egui::Context) {
        let Some(store) = self.library.as_ref() else {
            return;
        };
        if entry.media_kind.is_animated() {
            self.pending_image = None;
            self.preview = None;
            self.selected_path = None;
            self.selected_entry = None;
            self.live_media_path = None;
            let media_path = match store.resolve_existing_managed_file("library", &entry.image_path)
            {
                Ok(path) if path.is_file() => path,
                Ok(_) => {
                    self.status = format!("Managed media file is missing: {}", entry.original_name);
                    return;
                }
                Err(error) => {
                    self.status = format!("Could not resolve library media: {error}");
                    return;
                }
            };
            let thumbnail_path =
                match store.resolve_existing_managed_file("thumbnails", &entry.thumbnail_path) {
                    Ok(path) if path.is_file() => path,
                    _ => {
                        self.status =
                            format!("Preview thumbnail is missing for {}.", entry.original_name);
                        return;
                    }
                };
            match load_image(&thumbnail_path) {
                Ok(loaded) => {
                    let rgba = loaded.image.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    self.preview = Some(context.load_texture(
                        "animated-library-preview",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.live_media_path = Some(media_path);
                    self.selected_path = None;
                    self.selected_entry = Some(entry.clone());
                    self.image_info = None;
                    self.placement = entry.placement;
                    self.focal_x = entry.focal_point.x;
                    self.focal_y = entry.focal_point.y;
                    self.crop_zoom = entry.focal_point.zoom;
                    self.status = format!("Selected animated media · {}", entry.original_name);
                }
                Err(error) => self.status = format!("Could not load media thumbnail: {error}"),
            }
            return;
        }
        self.pending_image = None;
        self.selected_entry = None;
        self.selected_path = None;
        self.live_media_path = None;
        let path = match store.resolve_existing_managed_file("library", &entry.image_path) {
            Ok(path) if path.is_file() => path,
            Ok(_) => {
                self.status = format!("Managed wallpaper file is missing: {}", entry.original_name);
                return;
            }
            Err(error) => {
                self.status = format!("Could not resolve library image: {error}");
                return;
            }
        };
        self.start_image_load(path, Some(entry.clone()));
    }

    fn choose_image(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_file()
        else {
            return;
        };
        self.selected_entry = None;
        self.selected_path = None;
        self.live_media_path = None;
        self.start_image_load(path, None);
    }

    fn save_selected_settings(&mut self) -> bool {
        let Some(entry) = self.selected_entry.clone() else {
            return true;
        };
        let focal_point = FocalPoint::new(self.focal_x, self.focal_y).with_zoom(self.crop_zoom);
        let result = match self.library.as_ref() {
            Some(store) => store.update_placement(entry.id, self.placement, focal_point),
            None => {
                self.status = "Wallpaper library is unavailable.".to_owned();
                return false;
            }
        };
        match result {
            Ok(true) => {
                let mut updated = entry;
                updated.placement = self.placement;
                updated.focal_point = focal_point;
                self.selected_entry = Some(updated.clone());
                if let Some(item) = self
                    .library_entries
                    .iter_mut()
                    .find(|item| item.id == updated.id)
                {
                    *item = updated.clone();
                }
                self.status = format!("Placement saved for {}.", updated.original_name);
                true
            }
            Ok(false) => {
                self.status = "The selected library item no longer exists.".to_owned();
                false
            }
            Err(error) => {
                self.status = format!("Could not save placement settings: {error}");
                false
            }
        }
    }

    fn remove_selected(&mut self) {
        let Some(entry) = self.selected_entry.clone() else {
            self.confirm_remove = false;
            return;
        };
        #[cfg(windows)]
        self.stop_live_wallpaper();
        self.live_media_path = None;
        let Some(store) = self.library.as_ref() else {
            self.status = "Wallpaper library is unavailable.".to_owned();
            self.confirm_remove = false;
            return;
        };
        match store.remove(entry.id) {
            Ok(true) => {
                self.selected_entry = None;
                self.selected_path = None;
                self.live_media_path = None;
                self.image_info = None;
                self.preview = None;
                self.status = format!(
                    "Removed {} from Wust library. Original file was not touched.",
                    entry.original_name
                );
                self.refresh_library();
            }
            Ok(false) => {
                self.status = "The selected item no longer exists in the library.".to_owned()
            }
            Err(error) => self.status = format!("Could not remove library item: {error}"),
        }
        self.confirm_remove = false;
    }

    fn apply_wallpaper(&mut self) {
        if self.pending_apply.is_some() || !self.save_selected_settings() {
            return;
        }
        if self
            .selected_entry
            .as_ref()
            .is_some_and(|entry| entry.media_kind.is_animated())
        {
            self.apply_live_wallpaper();
            return;
        }
        #[cfg(windows)]
        {
            // Join the live renderer and release its WorkerW host before changing
            // the persistent Windows wallpaper. This prevents both surfaces
            // from competing during a live-to-static transition.
            self.live_wallpaper.take();
        }
        let Some(path) = self.selected_path.clone() else {
            self.status = "Choose a wallpaper first.".to_owned();
            return;
        };
        let placement = self.placement;
        let focal = FocalPoint::new(self.focal_x, self.focal_y).with_zoom(self.crop_zoom);
        let applied_entry = self.selected_entry.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result =
                crate::platform::apply_static_wallpaper_with_placement(&path, placement, focal)
                    .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.pending_apply = Some(PendingApply {
            receiver,
            entry: applied_entry,
        });
        self.status = "Applying wallpaper in background…".to_owned();
    }

    fn poll_pending_apply(&mut self, context: &egui::Context) {
        let Some(pending) = self.pending_apply.take() else {
            return;
        };
        let PendingApply { receiver, entry } = pending;
        match receiver.try_recv() {
            Ok(Ok(saved_path)) => {
                if let Some(store) = self.library.as_ref() {
                    if let Err(error) = sync_active_static_entry(store, entry.as_ref()) {
                        self.status = format!(
                            "Wallpaper applied · {} (could not persist active entry: {error})",
                            saved_path.display()
                        );
                        return;
                    }
                }
                self.status = format!("Wallpaper applied · {}", saved_path.display())
            }
            Ok(Err(error)) => self.status = format!("Could not apply wallpaper: {error}"),
            Err(TryRecvError::Empty) => {
                self.pending_apply = Some(PendingApply { receiver, entry });
                context.request_repaint_after(std::time::Duration::from_millis(30));
            }
            Err(TryRecvError::Disconnected) => {
                self.status = "Wallpaper apply worker stopped unexpectedly.".to_owned()
            }
        }
    }
    fn draw_preview(&mut self, ui: &mut egui::Ui, texture: &egui::TextureHandle) {
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let display_size = self.cached_display_size;
        let target_aspect = display_size.0 as f32 / display_size.1 as f32;
        let image_size = texture.size_vec2().max(egui::vec2(1.0, 1.0));
        let image_aspect = image_size.x / image_size.y;
        let (allocated, _) = ui.allocate_exact_size(available, egui::Sense::hover());

        if self.placement == WallpaperPlacement::Fill {
            // Non-destructive crop viewport: the full source remains visible behind the overlay.
            let fitted_size = if available.x / available.y > image_aspect {
                egui::vec2(available.y * image_aspect, available.y)
            } else {
                egui::vec2(available.x, available.x / image_aspect)
            };
            let image_rect = egui::Rect::from_center_size(allocated.center(), fitted_size);
            let (base_crop_width, base_crop_height) = if image_aspect > target_aspect {
                (target_aspect / image_aspect, 1.0)
            } else {
                (1.0, image_aspect / target_aspect)
            };
            let crop_width = (base_crop_width / self.crop_zoom).clamp(0.05, 1.0);
            let crop_height = (base_crop_height / self.crop_zoom).clamp(0.05, 1.0);
            let crop_left = (self.focal_x - crop_width / 2.0).clamp(0.0, 1.0 - crop_width);
            let crop_top = (self.focal_y - crop_height / 2.0).clamp(0.0, 1.0 - crop_height);
            let crop_rect = egui::Rect::from_min_max(
                egui::pos2(
                    image_rect.left() + crop_left * image_rect.width(),
                    image_rect.top() + crop_top * image_rect.height(),
                ),
                egui::pos2(
                    image_rect.left() + (crop_left + crop_width) * image_rect.width(),
                    image_rect.top() + (crop_top + crop_height) * image_rect.height(),
                ),
            );

            let crop_response = ui.interact(
                crop_rect,
                ui.id().with("crop_viewport"),
                egui::Sense::click_and_drag(),
            );
            if crop_response.drag_started() {
                self.crop_drag_last = crop_response.interact_pointer_pos();
            }
            if crop_response.dragged() {
                if let (Some(pointer), Some(previous)) =
                    (crop_response.interact_pointer_pos(), self.crop_drag_last)
                {
                    let delta = pointer - previous;
                    self.focal_x = (self.focal_x + delta.x / image_rect.width()).clamp(0.0, 1.0);
                    self.focal_y = (self.focal_y + delta.y / image_rect.height()).clamp(0.0, 1.0);
                    self.crop_drag_last = Some(pointer);
                }
            } else {
                self.crop_drag_last = None;
            }

            let painter = ui.painter();
            painter.rect_filled(allocated, 0.0, ui.visuals().extreme_bg_color);
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            let shade = egui::Color32::from_black_alpha(150);
            painter.rect_filled(
                egui::Rect::from_min_max(
                    image_rect.min,
                    egui::pos2(image_rect.right(), crop_rect.top()),
                ),
                0.0,
                shade,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(image_rect.left(), crop_rect.bottom()),
                    image_rect.max,
                ),
                0.0,
                shade,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(image_rect.left(), crop_rect.top()),
                    egui::pos2(crop_rect.left(), crop_rect.bottom()),
                ),
                0.0,
                shade,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(crop_rect.right(), crop_rect.top()),
                    egui::pos2(image_rect.right(), crop_rect.bottom()),
                ),
                0.0,
                shade,
            );
            draw_dashed_rect(
                painter,
                crop_rect,
                egui::Stroke::new(2.0_f32, egui::Color32::WHITE),
                9.0,
                5.0,
            );
            painter.rect_stroke(
                crop_rect,
                0.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_black_alpha(180)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                image_rect.left_top() + egui::vec2(8.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!("Crop · {} × {}", display_size.0, display_size.1),
                egui::FontId::proportional(11.0),
                egui::Color32::WHITE,
            );
            return;
        }

        let viewport_size = if available.x / available.y > target_aspect {
            egui::vec2(available.y * target_aspect, available.y)
        } else {
            egui::vec2(available.x, available.x / target_aspect)
        };
        let viewport = egui::Rect::from_center_size(allocated.center(), viewport_size);
        let (image_rect, uv) = match self.placement {
            WallpaperPlacement::Fit => {
                let scale = (viewport.width() / image_size.x).min(viewport.height() / image_size.y);
                (
                    egui::Rect::from_center_size(viewport.center(), image_size * scale),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                )
            }
            WallpaperPlacement::Stretch => (
                viewport,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            ),
            WallpaperPlacement::Center => {
                let pixel_scale = viewport.width() / display_size.0 as f32;
                (
                    egui::Rect::from_center_size(viewport.center(), image_size * pixel_scale),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                )
            }
            WallpaperPlacement::Fill => unreachable!(),
        };
        ui.painter()
            .rect_filled(viewport, 0.0, egui::Color32::BLACK);
        ui.painter()
            .image(texture.id(), image_rect, uv, egui::Color32::WHITE);
    }
}

impl eframe::App for WustApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("wust.theme_preference", self.theme_preference.clone());
    }

    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.library_initialized {
            self.initialize_library();
        }
        self.apply_theme_preference(context);
        if self.active_page == AppPage::Library {
            self.load_missing_thumbnails(context);
        }
        self.poll_pending_display_size(context);
        self.poll_pending_image(context);
        self.poll_pending_apply(context);
        #[cfg(windows)]
        self.poll_live_wallpaper(context);

        egui::TopBottomPanel::top("toolbar").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Wust");
                ui.separator();
                for (page, label) in [
                    (AppPage::Wallpaper, "Wallpaper"),
                    (AppPage::Library, "Library"),
                    (AppPage::Settings, "Settings"),
                ] {
                    if ui
                        .selectable_label(self.active_page == page, label)
                        .clicked()
                    {
                        self.active_page = page;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("v0.3");
                    match self.active_page {
                        AppPage::Wallpaper => {
                            let applying = self.pending_apply.is_some();
                            let animated_selected = self
                                .selected_entry
                                .as_ref()
                                .is_some_and(|entry| entry.media_kind.is_animated());
                            if ui
                                .add_enabled(
                                    (self.selected_path.is_some() || animated_selected)
                                        && !applying,
                                    egui::Button::new(if applying {
                                        "Applying…"
                                    } else if animated_selected {
                                        "Apply live"
                                    } else {
                                        "Apply"
                                    }),
                                )
                                .clicked()
                            {
                                self.apply_wallpaper();
                            }
                            if ui.button("Choose image").clicked() {
                                self.choose_image();
                            }
                        }
                        AppPage::Library => {
                            if ui.button("＋ Import").clicked() {
                                self.import_to_library(context);
                            }
                        }
                        AppPage::Settings => {}
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("status").show(context, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Status");
                ui.separator();
                ui.label(if self.status.is_empty() {
                    "Choose a wallpaper to get started."
                } else {
                    &self.status
                });
            });
        });

        match self.active_page {
            AppPage::Library => {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Wallpaper library");
                        ui.label(format!("{} items", self.library_entries.len()));
                        if ui.button("Rescan library").clicked() {
                            self.refresh_library();
                            self.status = "Library integrity scan completed.".to_owned();
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("Search by filename, format, or resolution…")
                                .desired_width(320.0),
                        );
                        if ui.button("Clear").clicked() {
                            self.search_query.clear();
                        }
                        let favorites = self.library_entries.iter().filter(|entry| entry.favorite).count();
                        ui.label(format!("★ {favorites} favorites"));
                        let attention = self.library_entries.iter().filter(|entry| {
                            let id = entry.id.to_string();
                            self.missing_image_ids.contains(&id) || self.missing_thumbnail_ids.contains(&id)
                        }).count();
                        if attention > 0 {
                            ui.colored_label(ui.visuals().warn_fg_color, format!("{attention} items need attention"));
                        }
                    });
                    ui.separator();

                    let query = self.search_query.trim().to_lowercase();
                    let entries: Vec<_> = self.library_entries.iter().filter(|entry| {
                        query.is_empty()
                            || entry.original_name.to_lowercase().contains(&query)
                            || entry.format.to_lowercase().contains(&query)
                            || format!("{}x{}", entry.width, entry.height).contains(&query)
                    }).cloned().collect();

                    if entries.is_empty() {
                        ui.centered_and_justified(|ui| {
                            if self.library_entries.is_empty() {
                                ui.label("Your library is empty. Import wallpapers to build your collection.");
                            } else {
                                ui.label("No wallpapers match your search.");
                            }
                        });
                    } else {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            let available_width = ui.available_width();
                            let columns = ((available_width / 174.0).floor() as usize).max(1);
                            egui::Grid::new("library_thumbnail_grid")
                                .num_columns(columns)
                                .spacing([12.0, 12.0])
                                .show(ui, |ui| {
                                    for (index, entry) in entries.iter().enumerate() {
                                        let tile_size = egui::vec2(158.0, 132.0);
                                        let (tile_rect, tile_response) =
                                            ui.allocate_exact_size(tile_size, egui::Sense::click());
                                        let id = entry.id.to_string();
                                        let selected = self.selected_entry.as_ref().is_some_and(|item| item.id == entry.id);
                                        let missing_image = self.missing_image_ids.contains(&id);
                                        let missing_thumbnail = self.missing_thumbnail_ids.contains(&id);
                                        let image_rect = egui::Rect::from_min_size(
                                            tile_rect.min,
                                            egui::vec2(158.0, 88.0),
                                        );
                                        if ui.is_rect_visible(image_rect)
                                            && !self.thumbnail_cache.contains_key(&entry.thumbnail_path)
                                            && self.requested_thumbnails.insert(entry.thumbnail_path.clone())
                                        {
                                            self.thumbnail_requests.push_back(entry.clone());
                                        }
                                        let visuals = ui.visuals();
                                        ui.painter().rect_filled(
                                            tile_rect,
                                            6.0,
                                            if selected { visuals.selection.bg_fill } else { visuals.widgets.inactive.bg_fill },
                                        );
                                        if let Some(texture) = self.thumbnail_cache
                                            .get(&entry.thumbnail_path)
                                            .and_then(Option::as_ref)
                                            .filter(|_| !missing_image && !missing_thumbnail)
                                        {
                                            ui.painter().image(
                                                texture.id(),
                                                image_rect.shrink(2.0),
                                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            ui.painter().rect_filled(image_rect.shrink(2.0), 4.0, visuals.faint_bg_color);
                                            let message = if missing_image {
                                        if entry.media_kind.is_animated() {
                                            "Media missing"
                                        } else {
                                            "Image missing"
                                        }
                                    } else if missing_thumbnail {
                                        "Thumbnail missing"
                                    } else {
                                        "Preview unavailable"
                                    };
                                            ui.painter().text(image_rect.center(), egui::Align2::CENTER_CENTER, message, egui::FontId::proportional(11.0), visuals.weak_text_color());
                                        }
                                        let star_rect = egui::Rect::from_min_size(
                                            image_rect.right_top() - egui::vec2(30.0, 0.0),
                                            egui::vec2(28.0, 26.0),
                                        );
                                        let star_response = ui.interact(
                                            star_rect,
                                            ui.id().with(("favorite", entry.id)),
                                            egui::Sense::click(),
                                        );
                                        let star_color = if entry.favorite || star_response.hovered() {
                                            visuals.warn_fg_color
                                        } else {
                                            visuals.weak_text_color()
                                        };
                                        if entry.favorite || star_response.hovered() {
                                            ui.painter().text(
                                                star_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                if entry.favorite { "★" } else { "☆" },
                                                egui::FontId::proportional(21.0),
                                                star_color,
                                            );
                                        }
                                        if star_response.hovered() {
                                            let bookmark_label = if entry.favorite {
                                                "Bookmarked"
                                            } else {
                                                "Bookmark"
                                            };
                                            let label_rect = egui::Rect::from_min_size(
                                                star_rect.left_top() - egui::vec2(58.0, 0.0),
                                                egui::vec2(56.0, 24.0),
                                            );
                                            ui.painter().rect_filled(
                                                label_rect,
                                                4.0,
                                                visuals.widgets.hovered.bg_fill,
                                            );
                                            ui.painter().text(
                                                label_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                bookmark_label,
                                                egui::FontId::proportional(9.0),
                                                visuals.text_color(),
                                            );
                                        }
                                        if star_response.clicked() {
                                            if let Some(store) = self.library.as_ref() {
                                                match store.update_favorite(entry.id, !entry.favorite) {
                                                    Ok(true) => {
                                                        if let Some(item) = self.library_entries.iter_mut().find(|item| item.id == entry.id) {
                                                            item.favorite = !item.favorite;
                                                        }
                                                        if let Some(item) = self.selected_entry.as_mut().filter(|item| item.id == entry.id) {
                                                            item.favorite = !item.favorite;
                                                        }
                                                    }
                                                    Ok(false) => self.status = "Library item no longer exists.".to_owned(),
                                                    Err(error) => self.status = format!("Could not update bookmark: {error}"),
                                                }
                                            }
                                        }
                                        ui.painter().text(
                                            egui::pos2(tile_rect.left() + 6.0, image_rect.bottom() + 13.0),
                                            egui::Align2::LEFT_CENTER,
                                            truncate_name(&entry.original_name, 21),
                                            egui::FontId::proportional(13.0),
                                            visuals.text_color(),
                                        );
                                        ui.painter().text(
                                            egui::pos2(tile_rect.left() + 6.0, image_rect.bottom() + 29.0),
                                            egui::Align2::LEFT_CENTER,
                                            if entry.media_kind.is_animated() {
                                                format!("Animated · {}", entry.format)
                                            } else {
                                                format!("{} × {} · {}", entry.width, entry.height, entry.format)
                                            },
                                            egui::FontId::proportional(10.0),
                                            visuals.weak_text_color(),
                                        );
                                        if selected {
                                            ui.painter().rect_stroke(
                                                tile_rect,
                                                6.0,
                                                egui::Stroke::new(2.0_f32, visuals.selection.stroke.color),
                                                egui::StrokeKind::Outside,
                                            );
                                        }
                                        if tile_response.clicked() && !star_response.clicked() {
                                            self.select_library_entry(entry, context);
                                            self.active_page = AppPage::Wallpaper;
                                        }
                                        if (index + 1) % columns == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                        });
                    }
                });
            }
            AppPage::Wallpaper => {
                egui::SidePanel::left("wallpaper_controls")
                    .resizable(false)
                    .default_width(290.0)
                    .show(context, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.heading("Wallpaper");
                            if ui.button("Browse library…").clicked() {
                                self.active_page = AppPage::Library;
                            }
                            let animated_selected = self
                                .selected_entry
                                .as_ref()
                                .is_some_and(|entry| entry.media_kind.is_animated());
                            if animated_selected {
                                ui.add_space(8.0);
                                ui.label("Animated playback");
                                #[cfg(windows)]
                                ui.horizontal_wrapped(|ui| {
                                    let runtime_active = self.live_wallpaper.is_some();
                                    if ui
                                        .add_enabled(runtime_active, egui::Button::new("Pause"))
                                        .clicked()
                                    {
                                        self.send_live_command(
                                            PlaybackCommand::Pause,
                                            "Playback paused.",
                                        );
                                    }
                                    if ui
                                        .add_enabled(runtime_active, egui::Button::new("Resume"))
                                        .clicked()
                                    {
                                        self.send_live_command(
                                            PlaybackCommand::Resume,
                                            "Playback resumed.",
                                        );
                                    }
                                    let stop_response = ui.add_enabled(
                                        runtime_active,
                                        egui::Button::new("Stop"),
                                    );
                                    if stop_response
                                        .on_hover_text(
                                            "Stops playback and releases the desktop host. Use Apply to start it again.",
                                        )
                                        .clicked()
                                    {
                                        self.stop_live_wallpaper();
                                    }
                                });
                                #[cfg(not(windows))]
                                ui.label("Live playback is supported on Windows only.");
                                ui.small(&self.live_status);
                            }
                            if self.selected_entry.is_some() {
                                if ui.button("Save placement").clicked() {
                                    self.save_selected_settings();
                                }
                                if ui.button("Remove from library…").clicked() {
                                    self.confirm_remove = true;
                                }
                            }
                            ui.add_space(10.0);
                            ui.separator();
                            ui.heading("Placement");
                            egui::ComboBox::from_label("Scaling mode")
                                .selected_text(match self.placement {
                                    WallpaperPlacement::Fill => "Fill / crop",
                                    WallpaperPlacement::Fit => "Fit",
                                    WallpaperPlacement::Stretch => "Stretch",
                                    WallpaperPlacement::Center => "Center",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.placement,
                                        WallpaperPlacement::Fill,
                                        "Fill / crop",
                                    );
                                    ui.selectable_value(
                                        &mut self.placement,
                                        WallpaperPlacement::Fit,
                                        "Fit",
                                    );
                                    ui.selectable_value(
                                        &mut self.placement,
                                        WallpaperPlacement::Stretch,
                                        "Stretch",
                                    );
                                    ui.selectable_value(
                                        &mut self.placement,
                                        WallpaperPlacement::Center,
                                        "Center",
                                    );
                                });
                            if self.placement == WallpaperPlacement::Fill {
                                ui.label("Crop position");
                                ui.label("Horizontal · X");
                                ui.add(
                                    egui::Slider::new(&mut self.focal_x, 0.0..=1.0)
                                        .show_value(true),
                                );
                                ui.label("Vertical · Y");
                                ui.add(
                                    egui::Slider::new(&mut self.focal_y, 0.0..=1.0)
                                        .show_value(true),
                                );
                                ui.label("Crop zoom");
                                ui.add(
                                    egui::Slider::new(&mut self.crop_zoom, 1.0..=4.0)
                                        .text("Zoom")
                                        .show_value(true),
                                );
                                ui.label("Drag inside the dashed crop frame to move it.");
                                ui.label("Increase zoom to unlock movement along an edge.");
                            }
                            ui.add_space(10.0);
                            ui.separator();
                            ui.heading("Image details");
                            if let Some(entry) = &self.selected_entry {
                                ui.label(&entry.original_name);
                                if entry.media_kind.is_animated() {
                                    ui.label(format!("Animated · {}", entry.format));
                                } else {
                                    ui.label(format!("{} × {} px", entry.width, entry.height));
                                }
                                ui.label(format!(
                                    "{} · {}",
                                    entry.format,
                                    format_bytes(entry.file_size_bytes)
                                ));
                                if self.missing_image_ids.contains(&entry.id.to_string()) {
                                    ui.colored_label(
                                        ui.visuals().error_fg_color,
                                        if entry.media_kind.is_animated() {
                                            "Managed media file is missing."
                                        } else {
                                            "Managed image is missing."
                                        },
                                    );
                                }
                            } else if let Some(info) = &self.image_info {
                                ui.label(
                                    info.path
                                        .file_name()
                                        .and_then(|name| name.to_str())
                                        .unwrap_or("Unknown"),
                                );
                                ui.label(format!("{} × {} px", info.width, info.height));
                                ui.label(format!(
                                    "{} · {}",
                                    info.format,
                                    format_bytes(info.file_size_bytes)
                                ));
                            } else {
                                ui.label("No image selected.");
                            }
                            ui.add_space(12.0);
                        });
                    });
                egui::CentralPanel::default().show(context, |ui| {
                    if self
                        .selected_entry
                        .as_ref()
                        .is_some_and(|entry| entry.media_kind.is_animated())
                    {
                        ui.small("The original Windows wallpaper is preserved while live playback starts. Placement settings are applied to the video.");
                    }
                    if let Some(texture) = self.preview.clone() {
                        self.draw_preview(ui, &texture);
                    } else {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                ui.heading("Your wallpaper preview");
                                ui.label("Choose an image or select any media from your library.");
                            });
                        });
                    }
                });
            }
            AppPage::Settings => {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.heading("Settings");
                    ui.add_space(12.0);
                    ui.label("Appearance");
                    egui::ComboBox::from_label("Theme")
                        .selected_text(match self.theme_preference.as_str() {
                            "light" => "Light",
                            "dark" => "Dark",
                            _ => "System",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.theme_preference,
                                "system".to_owned(),
                                "System",
                            );
                            ui.selectable_value(
                                &mut self.theme_preference,
                                "light".to_owned(),
                                "Light",
                            );
                            ui.selectable_value(
                                &mut self.theme_preference,
                                "dark".to_owned(),
                                "Dark",
                            );
                        });
                    ui.label("System follows the operating system appearance preference.");
                });
            }
        }

        if self.confirm_remove {
            egui::Window::new("Remove wallpaper from library?")
                .collapsible(false)
                .resizable(false)
                .show(context, |ui| {
                    ui.label("Wust removes only its managed image and thumbnail. The original imported file remains untouched.");
                    ui.horizontal(|ui| {
                        if ui.button("Remove managed copy").clicked() {
                            self.remove_selected();
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_remove = false;
                        }
                    });
                });
        }
    }
}

fn decode_thumbnail(path: &std::path::Path) -> Result<image::RgbaImage, String> {
    image::open(path)
        .map(|image| image.thumbnail(240, 140).to_rgba8())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod thumbnail_benchmark {
    use super::decode_thumbnail;
    use image::{ImageBuffer, Rgb};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    #[test]
    #[ignore = "run through scripts/benchmark-thumbnails.ps1 to record a local baseline"]
    fn thumbnail_decode_benchmark() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("wust-thumbnail-bench-{nonce}"));
        std::fs::create_dir_all(&root).expect("create benchmark directory");

        for (scenario, items, width, height) in [
            ("gallery", 32_usize, 480_u32, 270_u32),
            ("oversized", 8_usize, 1600_u32, 900_u32),
        ] {
            let mut input_bytes = 0_u64;
            for index in 0..items {
                let image = ImageBuffer::from_fn(width, height, |x, y| {
                    Rgb([
                        ((x as usize + index * 17) % 256) as u8,
                        ((y as usize + index * 29) % 256) as u8,
                        ((x as usize / 3 + y as usize / 5 + index * 11) % 256) as u8,
                    ])
                });
                let path = root.join(format!("{scenario}-{index:03}.jpg"));
                image.save(&path).expect("write benchmark fixture");
                input_bytes += std::fs::metadata(path).expect("fixture metadata").len();
            }

            let started = Instant::now();
            let mut output_pixels = 0_u64;
            for index in 0..items {
                let decoded = decode_thumbnail(&root.join(format!("{scenario}-{index:03}.jpg")))
                    .expect("decode generated thumbnail fixture");
                assert!(decoded.width() <= 240);
                assert!(decoded.height() <= 140);
                output_pixels += u64::from(decoded.width()) * u64::from(decoded.height());
            }
            println!(
                "thumbnail_benchmark,scenario={scenario},items={items},source_dimensions={width}x{height},input_bytes={input_bytes},output_pixels={output_pixels},elapsed_ms={}",
                started.elapsed().as_millis()
            );
        }

        std::fs::remove_dir_all(root).expect("remove benchmark fixtures");
    }
}

fn draw_dashed_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    dash_length: f32,
    gap_length: f32,
) {
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (start, end) in edges {
        let delta = end - start;
        let length = delta.length();
        if length <= 0.0 {
            continue;
        }
        let direction = delta / length;
        let mut offset = 0.0;
        while offset < length {
            let segment_end = (offset + dash_length).min(length);
            painter.line_segment(
                [start + direction * offset, start + direction * segment_end],
                stroke,
            );
            offset += dash_length + gap_length;
        }
    }
}

fn truncate_name(name: &str, max_chars: usize) -> String {
    let mut chars = name.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;

    if bytes as f64 >= MIB {
        format!("{:.2} MiB", bytes as f64 / MIB)
    } else if bytes as f64 >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::{format_bytes, sync_active_static_entry};
    use image::{DynamicImage, ImageFormat};
    use tempfile::tempdir;
    use wust_storage::{ImportOutcome, LibraryStore};

    #[test]
    fn formats_byte_sizes_with_binary_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
    }

    #[test]
    fn external_apply_clears_previous_active_static_entry() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("wall.png");
        DynamicImage::new_rgb8(8, 8)
            .save_with_format(&source, ImageFormat::Png)
            .unwrap();

        let store = LibraryStore::open(temp.path().join("wust")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import");
        };
        assert!(sync_active_static_entry(&store, Some(&entry)).unwrap());
        assert_eq!(
            store.active_static_entry().unwrap().map(|item| item.id),
            Some(entry.id)
        );

        assert!(sync_active_static_entry(&store, None).unwrap());
        assert!(store.active_static_entry().unwrap().is_none());
    }
}
