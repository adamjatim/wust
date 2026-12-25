//! Worker-owned libmpv playback engine.
//!
//! The UI and Windows host layer communicate with this crate through typed
//! commands/events. All libmpv handles and function pointers remain on one
//! dedicated worker thread.

use std::{
    env,
    ffi::{c_char, c_void, CStr, CString},
    path::{Path, PathBuf},
    ptr::NonNull,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread::{self, JoinHandle},
    time::Duration,
};

use libloading::Library;
use thiserror::Error;

const MPV_EVENT_NONE: i32 = 0;
const MPV_EVENT_SHUTDOWN: i32 = 1;
const MPV_EVENT_START_FILE: i32 = 6;
const MPV_EVENT_END_FILE: i32 = 7;
const MPV_EVENT_FILE_LOADED: i32 = 8;
const MPV_EVENT_VIDEO_RECONFIG: i32 = 17;
const MPV_EVENT_PLAYBACK_RESTART: i32 = 21;

type MpvCreate = unsafe extern "C" fn() -> *mut c_void;
type MpvSetOptionString = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> i32;
type MpvInitialize = unsafe extern "C" fn(*mut c_void) -> i32;
type MpvCommand = unsafe extern "C" fn(*mut c_void, *const *const c_char) -> i32;
type MpvGetProperty = unsafe extern "C" fn(*mut c_void, *const c_char, i32, *mut c_void) -> i32;
type MpvWaitEvent = unsafe extern "C" fn(*mut c_void, f64) -> *const MpvEvent;
type MpvTerminateDestroy = unsafe extern "C" fn(*mut c_void);
type MpvErrorString = unsafe extern "C" fn(i32) -> *const c_char;
type MpvClientApiVersion = unsafe extern "C" fn() -> u64;

#[repr(C)]
struct MpvEvent {
    event_id: i32,
    error: i32,
    _reply_userdata: u64,
    _data: *mut c_void,
}

struct MpvApi {
    create: MpvCreate,
    set_option_string: MpvSetOptionString,
    initialize: MpvInitialize,
    command: MpvCommand,
    get_property: MpvGetProperty,
    wait_event: MpvWaitEvent,
    terminate_destroy: MpvTerminateDestroy,
    error_string: MpvErrorString,
    client_api_version: MpvClientApiVersion,
    _library: Library,
}

impl MpvApi {
    fn load(explicit_path: Option<&Path>) -> Result<Self, String> {
        let library = match explicit_path {
            Some(path) => {
                // SAFETY: The library is retained for the lifetime of every resolved symbol.
                unsafe { Library::new(path) }.map_err(|error| {
                    format!("Could not load libmpv from {}: {error}", path.display())
                })?
            }
            None => load_from_candidates()?,
        };

        // SAFETY: Symbol names and signatures match the public libmpv client API.
        unsafe {
            Ok(Self {
                create: *library
                    .get::<MpvCreate>(b"mpv_create\0")
                    .map_err(|error| format!("Missing mpv_create: {error}"))?,
                set_option_string: *library
                    .get::<MpvSetOptionString>(b"mpv_set_option_string\0")
                    .map_err(|error| format!("Missing mpv_set_option_string: {error}"))?,
                initialize: *library
                    .get::<MpvInitialize>(b"mpv_initialize\0")
                    .map_err(|error| format!("Missing mpv_initialize: {error}"))?,
                command: *library
                    .get::<MpvCommand>(b"mpv_command\0")
                    .map_err(|error| format!("Missing mpv_command: {error}"))?,
                get_property: *library
                    .get::<MpvGetProperty>(b"mpv_get_property\0")
                    .map_err(|error| format!("Missing mpv_get_property: {error}"))?,
                wait_event: *library
                    .get::<MpvWaitEvent>(b"mpv_wait_event\0")
                    .map_err(|error| format!("Missing mpv_wait_event: {error}"))?,
                terminate_destroy: *library
                    .get::<MpvTerminateDestroy>(b"mpv_terminate_destroy\0")
                    .map_err(|error| format!("Missing mpv_terminate_destroy: {error}"))?,
                error_string: *library
                    .get::<MpvErrorString>(b"mpv_error_string\0")
                    .map_err(|error| format!("Missing mpv_error_string: {error}"))?,
                client_api_version: *library
                    .get::<MpvClientApiVersion>(b"mpv_client_api_version\0")
                    .map_err(|error| format!("Missing mpv_client_api_version: {error}"))?,
                _library: library,
            })
        }
    }

    fn error_message(&self, code: i32) -> String {
        // SAFETY: libmpv returns a static NUL-terminated message for valid error codes.
        let value = unsafe { (self.error_string)(code) };
        if value.is_null() {
            format!("unknown libmpv error ({code})")
        } else {
            // SAFETY: The returned pointer is valid and NUL-terminated.
            unsafe { CStr::from_ptr(value) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

fn load_from_candidates() -> Result<Library, String> {
    let mut candidates = Vec::new();
    if let Some(path) = env::var_os("WUST_LIBMPV_PATH") {
        candidates.push(PathBuf::from(path));
    }

    if let Ok(executable) = env::current_exe() {
        if let Some(directory) = executable.parent() {
            #[cfg(target_os = "windows")]
            {
                candidates.push(directory.join("libmpv-2.dll"));
                candidates.push(directory.join("mpv-2.dll"));
                candidates.push(directory.join("vendor/libmpv/windows-x86_64/bin/libmpv-2.dll"));
                candidates.push(directory.join("vendor/libmpv/windows-x86_64/bin/mpv-2.dll"));
            }
            #[cfg(target_os = "linux")]
            candidates.push(directory.join("libmpv.so.2"));
            #[cfg(target_os = "macos")]
            candidates.push(directory.join("libmpv.2.dylib"));
        }
    }

    // Development fallback: resolve the workspace-level vendor directory from
    // this crate's manifest location, independent of Cargo's target directory.
    #[cfg(target_os = "windows")]
    {
        let bundled_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/libmpv/windows-x86_64/bin");
        candidates.push(bundled_dir.join("libmpv-2.dll"));
        candidates.push(bundled_dir.join("mpv-2.dll"));
    }

    #[cfg(target_os = "windows")]
    candidates.extend([PathBuf::from("libmpv-2.dll"), PathBuf::from("mpv-2.dll")]);
    #[cfg(target_os = "linux")]
    candidates.push(PathBuf::from("libmpv.so.2"));
    #[cfg(target_os = "macos")]
    candidates.push(PathBuf::from("libmpv.2.dylib"));

    let mut failures = Vec::new();
    for candidate in candidates {
        // SAFETY: The loaded library is returned and retained by MpvApi.
        match unsafe { Library::new(&candidate) } {
            Ok(library) => return Ok(library),
            Err(error) => failures.push(format!("{}: {error}", candidate.display())),
        }
    }

    Err(format!(
        "Could not load libmpv. Set WUST_LIBMPV_PATH or place the Windows runtime in vendor/libmpv/windows-x86_64/bin. Include the runtime's dependent DLLs in that directory. Tried: {}",
        failures.join("; ")
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationTarget {
    /// Render into a native window owned by the platform layer.
    NativeWindow(usize),
    /// Decode without a visible surface; intended for tests only.
    Headless,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoLayout {
    /// Additional zoom in log2 units, matching mpv's video-zoom property.
    pub zoom: f64,
    /// Alignment across the available crop range (-1 = leading edge, 1 = trailing edge).
    pub align_x: f64,
    pub align_y: f64,
    /// 0.0 fits the full frame; 1.0 fills the target viewport.
    pub panscan: f64,
    pub keep_aspect: bool,
    pub unscaled: bool,
}

impl Default for VideoLayout {
    fn default() -> Self {
        Self {
            zoom: 0.0,
            align_x: 0.0,
            align_y: 0.0,
            panscan: 0.0,
            keep_aspect: true,
            unscaled: false,
        }
    }
}

impl VideoLayout {
    pub fn validate(self) -> Result<(), &'static str> {
        if !self.zoom.is_finite()
            || !self.align_x.is_finite()
            || !self.align_y.is_finite()
            || !(-1.0..=1.0).contains(&self.align_x)
            || !(-1.0..=1.0).contains(&self.align_y)
            || !self.panscan.is_finite()
            || !(0.0..=1.0).contains(&self.panscan)
        {
            return Err(
                "Video layout values must be finite, alignment must be between -1 and 1, and panscan must be between 0 and 1.",
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackConfig {
    pub library_path: Option<PathBuf>,
    pub target: PresentationTarget,
    pub muted: bool,
    pub looping: bool,
    pub video_layout: VideoLayout,
}

impl Default for PlaybackConfig {
    fn default() -> Self {
        Self {
            library_path: None,
            target: PresentationTarget::Headless,
            muted: true,
            looping: true,
            video_layout: VideoLayout::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PlaybackCommand {
    Load(PathBuf),
    Play,
    Pause,
    Resume,
    Stop,
    SeekSeconds(f64),
    QueryPosition { request_id: u64 },
    SetMuted(bool),
    SetVolume(f64),
    SetLooping(bool),
    SetVideoLayout(VideoLayout),
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    EngineReady {
        api_major: u64,
        api_minor: u64,
    },
    StartFile,
    FileLoaded,
    VideoReconfigured,
    PlaybackRestarted,
    PositionChanged {
        seconds: f64,
    },
    /// Response to one explicit position query; request IDs prevent stale-event reuse.
    PositionQueried {
        request_id: u64,
        seconds: f64,
    },
    /// Timing breakdown for a virtual-desktop player handoff, measured until
    /// libmpv reports playback restart on the new host.
    DesktopTransitionTiming {
        teardown_ms: u64,
        spawn_ms: u64,
        first_frame_ms: u64,
    },
    EndFile,
    ShutdownComplete,
    Error {
        operation: String,
        message: String,
    },
}

#[derive(Debug, Error)]
pub enum PlaybackWorkerError {
    #[error("Could not start the libmpv worker thread: {0}")]
    ThreadSpawn(#[from] std::io::Error),
    #[error("The libmpv worker has stopped.")]
    WorkerStopped,
}

/// Owns the command/event channels and joins the player worker on shutdown.
pub struct PlaybackController {
    commands: Sender<PlaybackCommand>,
    events: Receiver<PlaybackEvent>,
    worker: Option<JoinHandle<()>>,
}

impl PlaybackController {
    pub fn spawn(config: PlaybackConfig) -> Result<Self, PlaybackWorkerError> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("wust-libmpv-worker".to_owned())
            .spawn(move || run_worker(config, command_receiver, event_sender))?;

        Ok(Self {
            commands: command_sender,
            events: event_receiver,
            worker: Some(worker),
        })
    }

    pub fn send(&self, command: PlaybackCommand) -> Result<(), PlaybackWorkerError> {
        self.commands
            .send(command)
            .map_err(|_| PlaybackWorkerError::WorkerStopped)
    }

    pub fn try_recv(&self) -> Result<PlaybackEvent, TryRecvError> {
        self.events.try_recv()
    }

    /// Requests shutdown and joins the worker. Safe to call more than once.
    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.commands.send(PlaybackCommand::Shutdown);
            let _ = worker.join();
        }
    }
}

impl Drop for PlaybackController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct MpvSession {
    api: MpvApi,
    handle: NonNull<c_void>,
}

impl MpvSession {
    fn new(config: &PlaybackConfig) -> Result<Self, String> {
        config.video_layout.validate().map_err(str::to_owned)?;
        let api = MpvApi::load(config.library_path.as_deref())?;
        // SAFETY: The symbol was resolved from the retained libmpv library.
        let raw_handle = unsafe { (api.create)() };
        let handle = NonNull::new(raw_handle)
            .ok_or_else(|| "mpv_create returned a null handle".to_owned())?;
        let session = Self { api, handle };

        let (vo, wid) = match config.target {
            PresentationTarget::NativeWindow(hwnd) => ("gpu", Some(hwnd.to_string())),
            PresentationTarget::Headless => ("null", None),
        };
        let mut options = vec![
            ("config", "no".to_owned()),
            ("terminal", "no".to_owned()),
            ("idle", "yes".to_owned()),
            ("vo", vo.to_owned()),
            ("ao", "auto".to_owned()),
            (
                "keepaspect",
                if config.video_layout.keep_aspect {
                    "yes"
                } else {
                    "no"
                }
                .to_owned(),
            ),
            ("panscan", config.video_layout.panscan.to_string()),
            ("video-zoom", config.video_layout.zoom.to_string()),
            ("video-align-x", config.video_layout.align_x.to_string()),
            ("video-align-y", config.video_layout.align_y.to_string()),
            (
                "video-unscaled",
                if config.video_layout.unscaled {
                    "yes"
                } else {
                    "no"
                }
                .to_owned(),
            ),
            ("mute", if config.muted { "yes" } else { "no" }.to_owned()),
            (
                "loop-file",
                if config.looping { "inf" } else { "no" }.to_owned(),
            ),
        ];
        if let Some(wid) = wid {
            options.push(("wid", wid));
        }

        for (name, value) in options {
            session.set_option(name, &value)?;
        }

        // SAFETY: Options are configured before initialization and the handle is valid.
        let result = unsafe { (session.api.initialize)(session.handle.as_ptr()) };
        session.check(result, "mpv_initialize")?;
        Ok(session)
    }

    fn set_option(&self, name: &str, value: &str) -> Result<(), String> {
        let name = CString::new(name).map_err(|error| error.to_string())?;
        let value = CString::new(value).map_err(|error| error.to_string())?;
        // SAFETY: Both strings remain alive for the duration of the call.
        let result = unsafe {
            (self.api.set_option_string)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr())
        };
        self.check(result, "mpv_set_option_string")
    }

    fn command(&self, arguments: &[&str], operation: &str) -> Result<(), String> {
        let strings = arguments
            .iter()
            .map(|value| CString::new(*value).map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings
            .iter()
            .map(|value| value.as_ptr())
            .collect::<Vec<_>>();
        pointers.push(std::ptr::null());
        // SAFETY: The argv array is NUL-terminated and each CString outlives the call.
        let result = unsafe { (self.api.command)(self.handle.as_ptr(), pointers.as_ptr()) };
        self.check(result, operation)
    }

    fn load(&self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("Media file does not exist: {}", path.display()));
        }
        let absolute = path
            .canonicalize()
            .map_err(|error| format!("Could not resolve media path: {error}"))?;
        let value = absolute.to_string_lossy();
        self.command(&["loadfile", value.as_ref(), "replace"], "loadfile")
    }

    fn set_video_layout(&self, layout: VideoLayout) -> Result<(), String> {
        layout.validate().map_err(str::to_owned)?;
        self.command(
            &[
                "set",
                "keepaspect",
                if layout.keep_aspect { "yes" } else { "no" },
            ],
            "set keepaspect",
        )?;
        self.command(
            &["set", "panscan", &layout.panscan.to_string()],
            "set panscan",
        )?;
        self.command(
            &["set", "video-zoom", &layout.zoom.to_string()],
            "set video-zoom",
        )?;
        self.command(
            &["set", "video-align-x", &layout.align_x.to_string()],
            "set video-align-x",
        )?;
        self.command(
            &["set", "video-align-y", &layout.align_y.to_string()],
            "set video-align-y",
        )?;
        self.command(
            &[
                "set",
                "video-unscaled",
                if layout.unscaled { "yes" } else { "no" },
            ],
            "set video-unscaled",
        )
    }

    fn position_seconds(&self) -> Result<f64, String> {
        const MPV_FORMAT_DOUBLE: i32 = 5;
        let property = CString::new("time-pos").expect("static property name");
        let mut seconds = 0.0_f64;
        // SAFETY: The handle is valid, the property name is NUL-terminated, and the
        // output pointer refers to a live f64 matching MPV_FORMAT_DOUBLE.
        let result = unsafe {
            (self.api.get_property)(
                self.handle.as_ptr(),
                property.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut seconds as *mut f64).cast(),
            )
        };
        self.check(result, "mpv_get_property(time-pos)")?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("libmpv returned an invalid playback position.".to_owned());
        }
        Ok(seconds)
    }

    fn wait_event(&self, timeout: Duration) -> Option<i32> {
        // SAFETY: The handle is valid. Event storage remains valid until the next wait call.
        let event = unsafe { (self.api.wait_event)(self.handle.as_ptr(), timeout.as_secs_f64()) };
        if event.is_null() {
            return None;
        }
        // SAFETY: libmpv returned a valid event pointer.
        let event = unsafe { &*event };
        if event.error < 0 {
            eprintln!(
                "Wust libmpv event {}: {}",
                event.event_id,
                self.api.error_message(event.error)
            );
        }
        Some(event.event_id)
    }

    fn check(&self, result: i32, operation: &str) -> Result<(), String> {
        if result < 0 {
            Err(format!(
                "{operation} failed: {}",
                self.api.error_message(result)
            ))
        } else {
            Ok(())
        }
    }
}

impl Drop for MpvSession {
    fn drop(&mut self) {
        // SAFETY: This session uniquely owns the handle and destroys it exactly once.
        unsafe { (self.api.terminate_destroy)(self.handle.as_ptr()) };
    }
}

fn run_worker(
    config: PlaybackConfig,
    commands: Receiver<PlaybackCommand>,
    events: Sender<PlaybackEvent>,
) {
    let session = match MpvSession::new(&config) {
        Ok(session) => session,
        Err(message) => {
            let _ = events.send(PlaybackEvent::Error {
                operation: "initialize".to_owned(),
                message,
            });
            let _ = events.send(PlaybackEvent::ShutdownComplete);
            return;
        }
    };

    let version = unsafe { (session.api.client_api_version)() };
    let _ = events.send(PlaybackEvent::EngineReady {
        api_major: version >> 16,
        api_minor: version & 0xffff,
    });

    let mut shutting_down = false;
    while !shutting_down {
        match commands.recv_timeout(Duration::from_millis(20)) {
            Ok(PlaybackCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                shutting_down = true;
            }
            Ok(command) => handle_command(&session, command, &events),
            Err(RecvTimeoutError::Timeout) => {}
        }

        while let Some(event_id) = session.wait_event(Duration::ZERO) {
            if event_id == MPV_EVENT_NONE {
                break;
            }
            let event = match event_id {
                MPV_EVENT_START_FILE => Some(PlaybackEvent::StartFile),
                MPV_EVENT_FILE_LOADED => Some(PlaybackEvent::FileLoaded),
                MPV_EVENT_VIDEO_RECONFIG => Some(PlaybackEvent::VideoReconfigured),
                MPV_EVENT_PLAYBACK_RESTART => Some(PlaybackEvent::PlaybackRestarted),
                MPV_EVENT_END_FILE => Some(PlaybackEvent::EndFile),
                MPV_EVENT_SHUTDOWN => {
                    shutting_down = true;
                    None
                }
                _ => None,
            };
            if let Some(event) = event {
                let _ = events.send(event);
            }
            if shutting_down {
                break;
            }
        }
    }

    let _ = session.command(&["stop"], "stop during shutdown");
    drop(session);
    let _ = events.send(PlaybackEvent::ShutdownComplete);
}

fn handle_command(session: &MpvSession, command: PlaybackCommand, events: &Sender<PlaybackEvent>) {
    let (operation, result) = match command {
        PlaybackCommand::Load(path) => ("load", session.load(&path)),
        PlaybackCommand::Play | PlaybackCommand::Resume => {
            ("resume", session.command(&["set", "pause", "no"], "resume"))
        }
        PlaybackCommand::Pause => ("pause", session.command(&["set", "pause", "yes"], "pause")),
        PlaybackCommand::Stop => ("stop", session.command(&["stop"], "stop")),
        PlaybackCommand::SeekSeconds(position) => {
            if !position.is_finite() || position < 0.0 {
                (
                    "seek",
                    Err("Seek position must be a finite non-negative number.".to_owned()),
                )
            } else {
                (
                    "seek",
                    session.command(
                        &["seek", &format!("{position:.3}"), "absolute+exact"],
                        "seek",
                    ),
                )
            }
        }
        PlaybackCommand::QueryPosition { request_id } => match session.position_seconds() {
            Ok(seconds) => {
                let _ = events.send(PlaybackEvent::PositionQueried {
                    request_id,
                    seconds,
                });
                ("query position", Ok(()))
            }
            Err(message) => ("query position", Err(message)),
        },
        PlaybackCommand::SetMuted(muted) => (
            "set mute",
            session.command(
                &["set", "mute", if muted { "yes" } else { "no" }],
                "set mute",
            ),
        ),
        PlaybackCommand::SetVolume(volume) => {
            if !volume.is_finite() || !(0.0..=100.0).contains(&volume) {
                (
                    "set volume",
                    Err("Volume must be between 0 and 100.".to_owned()),
                )
            } else {
                (
                    "set volume",
                    session.command(&["set", "volume", &format!("{volume:.1}")], "set volume"),
                )
            }
        }
        PlaybackCommand::SetLooping(enabled) => (
            "set looping",
            session.command(
                &["set", "loop-file", if enabled { "inf" } else { "no" }],
                "set loop-file",
            ),
        ),
        PlaybackCommand::SetVideoLayout(layout) => {
            ("set video layout", session.set_video_layout(layout))
        }
        PlaybackCommand::Shutdown => ("shutdown", Ok(())),
    };

    if let Err(message) = result {
        let _ = events.send(PlaybackEvent::Error {
            operation: operation.to_owned(),
            message,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{PlaybackCommand, PlaybackConfig, PlaybackEvent, PresentationTarget};

    #[test]
    fn default_config_is_muted_headless_and_looping() {
        let config = PlaybackConfig::default();
        assert_eq!(config.target, PresentationTarget::Headless);
        assert!(config.muted);
        assert!(config.looping);
        assert!(config.library_path.is_none());
        assert_eq!(config.video_layout, super::VideoLayout::default());
        assert!(config.video_layout.validate().is_ok());
        assert!(super::VideoLayout {
            align_x: 1.5,
            ..super::VideoLayout::default()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn command_types_cover_basic_playback_lifecycle() {
        let commands = [
            PlaybackCommand::Play,
            PlaybackCommand::Pause,
            PlaybackCommand::Resume,
            PlaybackCommand::Stop,
            PlaybackCommand::SetVideoLayout(super::VideoLayout::default()),
            PlaybackCommand::Shutdown,
        ];
        assert_eq!(commands.len(), 6);
        let event = PlaybackEvent::PositionQueried {
            request_id: 7,
            seconds: 12.5,
        };
        assert_eq!(
            event,
            PlaybackEvent::PositionQueried {
                request_id: 7,
                seconds: 12.5
            }
        );
    }
}
