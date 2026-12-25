#![cfg(windows)]

use libloading::Library;
use std::{
    env,
    error::Error,
    ffi::{c_char, c_void, CStr, CString},
    path::{Path, PathBuf},
    ptr::{null, null_mut, NonNull},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
        PostQuitMessage, RegisterClassW, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
        CW_USEDEFAULT, MSG, PM_REMOVE, SW_SHOW, WM_DESTROY, WM_QUIT, WNDCLASSW,
        WS_OVERLAPPEDWINDOW,
    },
};

const MPV_EVENT_NONE: i32 = 0;
const MPV_EVENT_START_FILE: i32 = 6;
const MPV_EVENT_FILE_LOADED: i32 = 8;
const MPV_EVENT_VIDEO_RECONFIG: i32 = 17;
const MPV_EVENT_PLAYBACK_RESTART: i32 = 21;

const WINDOW_CLASS: &[u16] = &[
    b'W' as u16,
    b'u' as u16,
    b's' as u16,
    b't' as u16,
    b'M' as u16,
    b'p' as u16,
    b'v' as u16,
    b'W' as u16,
    b'i' as u16,
    b'n' as u16,
    b'd' as u16,
    b'o' as u16,
    b'w' as u16,
    0,
];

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
            // SAFETY: The Library is retained by MpvApi while its function pointers are used.
            unsafe { Library::new(path)? }
        } else {
            let path = env::var_os("WUST_LIBMPV_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("libmpv-2.dll"));
            // SAFETY: The Library is retained by MpvApi while its function pointers are used.
            unsafe { Library::new(path)? }
        };

        // SAFETY: Symbols and signatures match the public libmpv client API.
        unsafe {
            Ok(Self {
                create: *library.get(b"mpv_create\0")?,
                set_option_string: *library.get(b"mpv_set_option_string\0")?,
                initialize: *library.get(b"mpv_initialize\0")?,
                command: *library.get(b"mpv_command\0")?,
                wait_event: *library.get(b"mpv_wait_event\0")?,
                terminate_destroy: *library.get(b"mpv_terminate_destroy\0")?,
                error_string: *library.get(b"mpv_error_string\0")?,
                client_api_version: *library.get(b"mpv_client_api_version\0")?,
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
            // SAFETY: The pointer is guaranteed to reference a NUL-terminated string.
            unsafe { CStr::from_ptr(value) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

struct MpvSession {
    api: MpvApi,
    handle: NonNull<c_void>,
}

impl MpvSession {
    fn new(api: MpvApi, hwnd: HWND) -> Result<Self, Box<dyn Error>> {
        // SAFETY: mpv_create is a valid function pointer from the retained DLL.
        let handle =
            NonNull::new(unsafe { (api.create)() }).ok_or("mpv_create returned a null handle")?;
        let session = Self { api, handle };

        let native_window_id = (hwnd as usize).to_string();
        for (name, value) in [
            ("config", "no"),
            ("terminal", "no"),
            ("idle", "yes"),
            ("vo", "gpu"),
            ("wid", native_window_id.as_str()),
            ("ao", "null"),
            ("mute", "yes"),
            ("loop-file", "inf"),
        ] {
            session.set_option(name, value)?;
        }

        // SAFETY: Options are configured and the handle is valid.
        let result = unsafe { (session.api.initialize)(session.handle.as_ptr()) };
        session.check(result, "mpv_initialize")?;
        Ok(session)
    }

    fn set_option(&self, name: &str, value: &str) -> Result<(), Box<dyn Error>> {
        let name = CString::new(name)?;
        let value = CString::new(value)?;
        // SAFETY: The C strings remain alive for the duration of the call.
        let result = unsafe {
            (self.api.set_option_string)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr())
        };
        self.check(result, "mpv_set_option_string")
    }

    fn command(&self, arguments: &[&str]) -> Result<(), Box<dyn Error>> {
        let strings = arguments
            .iter()
            .map(|argument| CString::new(*argument))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings
            .iter()
            .map(|value| value.as_ptr())
            .collect::<Vec<_>>();
        pointers.push(null());
        // SAFETY: The pointer array is NUL-terminated and all strings outlive the call.
        let result = unsafe { (self.api.command)(self.handle.as_ptr(), pointers.as_ptr()) };
        self.check(result, "mpv_command")
    }

    fn poll_events(&self) {
        // SAFETY: The mpv handle is valid; timeout zero makes this a non-blocking poll.
        let event = unsafe { (self.api.wait_event)(self.handle.as_ptr(), 0.0) };
        if event.is_null() {
            return;
        }
        // SAFETY: The event pointer remains valid until the next mpv_wait_event call.
        match unsafe { (*event).event_id } {
            MPV_EVENT_NONE => {}
            MPV_EVENT_START_FILE => println!("libmpv event: start-file"),
            MPV_EVENT_FILE_LOADED => println!("libmpv event: file-loaded"),
            MPV_EVENT_VIDEO_RECONFIG => println!("libmpv event: video-reconfig"),
            MPV_EVENT_PLAYBACK_RESTART => println!("libmpv event: playback-restart"),
            other => println!("libmpv event: {other}"),
        }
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
        // SAFETY: This session uniquely owns and destroys the mpv handle exactly once.
        unsafe { (self.api.terminate_destroy)(self.handle.as_ptr()) };
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_DESTROY {
        // SAFETY: Posting WM_QUIT is valid from the window's owning thread.
        unsafe { PostQuitMessage(0) };
        return 0;
    }

    // SAFETY: Unhandled messages are delegated to the standard Win32 procedure.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn create_host_window() -> Result<HWND, Box<dyn Error>> {
    // SAFETY: Null requests the current executable module handle.
    let instance = unsafe { GetModuleHandleW(null()) };
    if instance.is_null() {
        return Err(format!("GetModuleHandleW failed: {}", unsafe { GetLastError() }).into());
    }

    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: WINDOW_CLASS.as_ptr(),
    };

    // SAFETY: The class structure and its string pointers remain valid during registration.
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(format!("RegisterClassW failed: {}", unsafe { GetLastError() }).into());
    }

    let title = "Wust libmpv native-window PoC\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    // SAFETY: Class and title strings are NUL-terminated and valid for the call.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            WINDOW_CLASS.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            960,
            540,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err(format!("CreateWindowExW failed: {}", unsafe { GetLastError() }).into());
    }

    // SAFETY: hwnd is a valid window returned by CreateWindowExW.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
    }
    Ok(hwnd)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let media = PathBuf::from(args.next().ok_or(
        "usage: wust-libmpv-native-window <media-file> [--libmpv PATH] [--runtime-seconds N]",
    )?);
    let mut library_path = None;
    let mut runtime_seconds = 60_u64;

    while let Some(argument) = args.next() {
        if argument == "--libmpv" {
            library_path = Some(PathBuf::from(
                args.next().ok_or("--libmpv requires a path")?,
            ));
        } else if argument == "--runtime-seconds" {
            runtime_seconds = args
                .next()
                .ok_or("--runtime-seconds requires a value")?
                .to_string_lossy()
                .parse()?;
            if runtime_seconds == 0 {
                return Err("runtime must be greater than zero".into());
            }
        } else {
            return Err(format!("unexpected argument: {}", argument.to_string_lossy()).into());
        }
    }

    if !media.is_file() {
        return Err(format!("media file does not exist: {}", media.display()).into());
    }

    let api = MpvApi::load(library_path.as_deref())?;
    // SAFETY: mpv_client_api_version is a zero-argument query from the loaded DLL.
    let version = unsafe { (api.client_api_version)() };
    let major = version >> 16;
    let minor = version & 0xffff;
    if major < 2 {
        return Err(format!("libmpv API {major}.{minor} is too old; API 2.0+ required").into());
    }
    println!("libmpv client API: {major}.{minor}");

    let hwnd = create_host_window()?;
    let session = MpvSession::new(api, hwnd)?;
    let canonical_media = media.canonicalize()?;
    let media_argument = canonical_media.to_string_lossy();
    session.command(&["loadfile", media_argument.as_ref(), "replace"])?;

    println!("Native window is visible. Close the window or wait for the runtime limit.");
    println!("Audio is muted; playback loops; output is rendered into the Win32 host window.");

    let deadline = Instant::now() + Duration::from_secs(runtime_seconds);
    // SAFETY: MSG is a Win32 C-compatible message structure; zero is a valid
    // initial state before PeekMessageW populates its fields.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    let mut running = true;

    while running && Instant::now() < deadline {
        // Drain the Win32 queue without blocking so the runtime limit and libmpv
        // event polling continue to make progress.
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_QUIT {
                running = false;
                break;
            }
            // SAFETY: message was populated by PeekMessageW.
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        if running {
            session.poll_events();
            thread::sleep(Duration::from_millis(10));
        }
    }

    drop(session);
    // SAFETY: The host window is destroyed after libmpv has released its embedding.
    unsafe { DestroyWindow(hwnd) };
    println!("Native-window PoC exited cleanly.");
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("FAIL: {error}");
        std::process::exit(1);
    }
}
