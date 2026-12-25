use libloading::Library;
use std::{
    env,
    error::Error,
    ffi::{c_char, c_void, CStr, CString, OsString},
    path::{Path, PathBuf},
    ptr::NonNull,
    time::{Duration, Instant},
};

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
type MpvWaitEvent = unsafe extern "C" fn(*mut c_void, f64) -> *const MpvEvent;
type MpvTerminateDestroy = unsafe extern "C" fn(*mut c_void);
type MpvErrorString = unsafe extern "C" fn(i32) -> *const c_char;
type MpvClientApiVersion = unsafe extern "C" fn() -> u64;

#[repr(C)]
struct MpvEvent {
    event_id: i32,
    error: i32,
    reply_userdata: u64,
    data: *mut c_void,
}

struct MpvApi {
    _library: Library,
    create: MpvCreate,
    set_option_string: MpvSetOptionString,
    initialize: MpvInitialize,
    command: MpvCommand,
    wait_event: MpvWaitEvent,
    terminate_destroy: MpvTerminateDestroy,
    error_string: MpvErrorString,
    client_api_version: MpvClientApiVersion,
}

impl MpvApi {
    fn load(explicit_path: Option<&Path>) -> Result<Self, Box<dyn Error>> {
        let library = if let Some(path) = explicit_path {
            // SAFETY: The library is kept alive in MpvApi for as long as its function
            // pointers can be called.
            unsafe { Library::new(path)? }
        } else {
            load_from_candidates()?
        };

        // SAFETY: These names and signatures match the public libmpv client API.
        // The Library remains owned by this struct for the lifetime of every pointer.
        unsafe {
            Ok(Self {
                create: *library.get::<MpvCreate>(b"mpv_create\0")?,
                set_option_string: *library
                    .get::<MpvSetOptionString>(b"mpv_set_option_string\0")?,
                initialize: *library.get::<MpvInitialize>(b"mpv_initialize\0")?,
                command: *library.get::<MpvCommand>(b"mpv_command\0")?,
                wait_event: *library.get::<MpvWaitEvent>(b"mpv_wait_event\0")?,
                terminate_destroy: *library
                    .get::<MpvTerminateDestroy>(b"mpv_terminate_destroy\0")?,
                error_string: *library.get::<MpvErrorString>(b"mpv_error_string\0")?,
                client_api_version: *library
                    .get::<MpvClientApiVersion>(b"mpv_client_api_version\0")?,
                _library: library,
            })
        }
    }

    fn client_api_version(&self) -> u64 {
        // SAFETY: This is a zero-argument query exported by the loaded libmpv DLL.
        unsafe { (self.client_api_version)() }
    }

    fn error_message(&self, code: i32) -> String {
        // SAFETY: mpv_error_string returns a static string for a valid error code.
        let message = unsafe { (self.error_string)(code) };
        if message.is_null() {
            format!("unknown libmpv error ({code})")
        } else {
            // SAFETY: libmpv guarantees a NUL-terminated string.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

fn load_from_candidates() -> Result<Library, Box<dyn Error>> {
    let mut candidates = Vec::new();

    if let Some(path) = env::var_os("WUST_LIBMPV_PATH") {
        candidates.push(PathBuf::from(path));
    }

    if let Ok(executable) = env::current_exe() {
        if let Some(directory) = executable.parent() {
            #[cfg(target_os = "windows")]
            candidates.push(directory.join("libmpv-2.dll"));
            #[cfg(target_os = "windows")]
            candidates.push(directory.join("mpv-2.dll"));
            #[cfg(target_os = "linux")]
            candidates.push(directory.join("libmpv.so.2"));
            #[cfg(target_os = "macos")]
            candidates.push(directory.join("libmpv.2.dylib"));
        }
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
        "could not load libmpv; set WUST_LIBMPV_PATH to the full library path. Tried: {}",
        failures.join("; ")
    )
    .into())
}

struct MpvSession {
    api: MpvApi,
    handle: NonNull<c_void>,
}

impl MpvSession {
    fn new(api: MpvApi) -> Result<Self, Box<dyn Error>> {
        // SAFETY: Function pointer was resolved from the loaded libmpv library.
        let handle = unsafe { (api.create)() };
        let handle = NonNull::new(handle).ok_or("mpv_create returned a null handle")?;

        let session = Self { api, handle };
        for (name, value) in [
            ("config", "no"),
            ("terminal", "no"),
            ("idle", "yes"),
            ("vo", "null"),
            ("ao", "null"),
            ("mute", "yes"),
            ("loop-file", "inf"),
        ] {
            session.set_option(name, value)?;
        }

        // SAFETY: The handle is valid and all options are set before initialization.
        let result = unsafe { (session.api.initialize)(session.handle.as_ptr()) };
        session.check(result, "mpv_initialize")?;
        Ok(session)
    }

    fn set_option(&self, name: &str, value: &str) -> Result<(), Box<dyn Error>> {
        let name = CString::new(name)?;
        let value = CString::new(value)?;
        // SAFETY: Both C strings live through the call and the handle is initialized
        // as an mpv context (but not yet initialized).
        let result = unsafe {
            (self.api.set_option_string)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr())
        };
        self.check(result, "mpv_set_option_string")
    }

    fn command(&self, arguments: &[&str]) -> Result<(), Box<dyn Error>> {
        let strings = arguments
            .iter()
            .map(|value| CString::new(*value))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings
            .iter()
            .map(|value| value.as_ptr())
            .collect::<Vec<_>>();
        pointers.push(std::ptr::null());

        // SAFETY: The argument vector is NUL-terminated and every CString remains
        // alive until mpv_command returns.
        let result = unsafe { (self.api.command)(self.handle.as_ptr(), pointers.as_ptr()) };
        self.check(result, "mpv_command")
    }

    fn wait_event(&self, timeout: Duration) -> i32 {
        // SAFETY: The handle is valid; the returned event is inspected only while
        // the next wait_event call has not invalidated its storage.
        let event = unsafe { (self.api.wait_event)(self.handle.as_ptr(), timeout.as_secs_f64()) };
        if event.is_null() {
            return MPV_EVENT_NONE;
        }

        // SAFETY: libmpv returns a valid mpv_event pointer until the next wait call.
        let event = unsafe { &*event };
        if event.error < 0 {
            eprintln!(
                "libmpv event {} reported: {}",
                event.event_id,
                self.api.error_message(event.error)
            );
        }
        event.event_id
    }

    fn check(&self, result: i32, operation: &str) -> Result<(), Box<dyn Error>> {
        if result < 0 {
            Err(format!("{operation} failed: {}", self.api.error_message(result)).into())
        } else {
            Ok(())
        }
    }
}

impl Drop for MpvSession {
    fn drop(&mut self) {
        // SAFETY: This session uniquely owns the mpv handle and destroys it once.
        unsafe { (self.api.terminate_destroy)(self.handle.as_ptr()) };
    }
}

fn parse_args() -> Result<(PathBuf, Duration, Option<PathBuf>), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let mut media: Option<OsString> = None;
    let mut runtime_seconds = 15_u64;
    let mut library_path = None;

    while let Some(argument) = args.next() {
        if argument == "--runtime-seconds" {
            let value = args.next().ok_or("--runtime-seconds requires a value")?;
            runtime_seconds = value.to_string_lossy().parse()?;
            if runtime_seconds == 0 {
                return Err("runtime must be greater than zero".into());
            }
        } else if argument == "--libmpv" {
            library_path = Some(PathBuf::from(
                args.next().ok_or("--libmpv requires a path")?,
            ));
        } else if argument == "--help" || argument == "-h" {
            println!(
                "Usage: wust-libmpv-poc <media-file> [--runtime-seconds N] [--libmpv PATH]\n\
                 Loads media with video/audio output disabled, muted, and looping enabled.\n\
                 Set WUST_LIBMPV_PATH to select the libmpv shared library."
            );
            std::process::exit(0);
        } else if media.is_none() {
            media = Some(argument);
        } else {
            return Err(format!("unexpected argument: {}", argument.to_string_lossy()).into());
        }
    }

    let media = media.ok_or("a media file is required; pass --help for usage")?;
    Ok((
        PathBuf::from(media),
        Duration::from_secs(runtime_seconds),
        library_path,
    ))
}

fn run() -> Result<(), Box<dyn Error>> {
    let (media, runtime, library_path) = parse_args()?;
    if !media.is_file() {
        return Err(format!("media file does not exist: {}", media.display()).into());
    }

    let api = MpvApi::load(library_path.as_deref())?;
    let api_version = api.client_api_version();
    let api_major = api_version >> 16;
    let api_minor = api_version & 0xffff;
    if api_major < 2 {
        return Err(format!(
            "libmpv client API {api_major}.{api_minor} is too old; API 2.0 or newer is required"
        )
        .into());
    }
    println!("libmpv client API: {api_major}.{api_minor}");
    let session = MpvSession::new(api)?;
    let media_path = media.canonicalize()?;
    let media_argument = media_path.to_string_lossy();

    println!("libmpv loaded; starting decode smoke test.");
    println!("Media: {}", media_path.display());
    println!("Runtime limit: {} seconds", runtime.as_secs());
    println!("Policy: muted, no video/audio output, loop enabled.");

    session.command(&["loadfile", media_argument.as_ref(), "replace"])?;

    let deadline = Instant::now() + runtime;
    let mut file_loaded = false;
    let mut end_file = false;

    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = session.wait_event(remaining.min(Duration::from_millis(250)));
        match event {
            MPV_EVENT_START_FILE => println!("event: start-file"),
            MPV_EVENT_FILE_LOADED => {
                file_loaded = true;
                println!("event: file-loaded");
            }
            MPV_EVENT_VIDEO_RECONFIG => println!("event: video-reconfig"),
            MPV_EVENT_PLAYBACK_RESTART => println!("event: playback-restart"),
            MPV_EVENT_END_FILE => {
                end_file = true;
                println!("event: end-file");
                break;
            }
            MPV_EVENT_SHUTDOWN => {
                println!("event: shutdown");
                break;
            }
            MPV_EVENT_NONE => {}
            other => println!("event: unknown({other})"),
        }
    }

    if !file_loaded {
        return Err("libmpv did not report file-loaded before the runtime limit".into());
    }

    println!("PASS: libmpv initialized and loaded the media (end-file observed: {end_file}).");
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("FAIL: {error}");
        std::process::exit(1);
    }
}
