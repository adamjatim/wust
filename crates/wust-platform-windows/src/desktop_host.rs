use std::{
    ptr::{null, null_mut},
    sync::mpsc,
    thread::{self, JoinHandle},
};

use thiserror::Error;
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM, ERROR_CLASS_ALREADY_EXISTS},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows,
        FindWindowExW, FindWindowW, GetMessageW, GetSystemMetrics, IsWindow, PostMessageW,
        PostQuitMessage, PostThreadMessageW, RegisterClassW, SendMessageTimeoutW, SetWindowPos,
        ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, SM_CXSCREEN, SM_CYSCREEN,
        SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_QUIT,
        WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
    },
};

const PROGMAN_CLASS: &[u16] = &[80, 114, 111, 103, 109, 97, 110, 0];
const DEF_VIEW_CLASS: &[u16] = &[
    83, 72, 69, 76, 76, 68, 76, 76, 95, 68, 101, 102, 86, 105, 101, 119, 0,
];
const WORKER_W_CLASS: &[u16] = &[87, 111, 114, 107, 101, 114, 87, 0];
const WINDOW_CLASS: &[u16] = &[
    87, 117, 115, 116, 87, 111, 114, 107, 101, 114, 87, 72, 111, 115, 116, 0,
];
const WM_SPAWN_WORKER: u32 = 0x052C;

/// Errors produced while creating or managing the native desktop host.
#[derive(Debug, Error)]
pub enum DesktopHostError {
    #[error("Windows desktop host API failed: {0}")]
    Api(String),
    #[error("The desktop host thread exited before it could initialize.")]
    StartupChannelClosed,
    #[error("Could not start the desktop host thread: {0}")]
    ThreadSpawn(#[from] std::io::Error),
}

/// Owns a child HWND hosted by Explorer's WorkerW desktop layer.
///
/// The HWND and message pump are created and destroyed on one dedicated thread.
/// The native handle is exposed as an integer so it can be passed to a renderer
/// without transferring ownership of the HWND across threads.
pub struct WorkerWHost {
    hwnd: usize,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl WorkerWHost {
    /// Creates a primary-display wallpaper surface behind the desktop icons.
    ///
    /// This uses undocumented Explorer WorkerW behavior and is therefore
    /// best-effort. It does not pin the surface across virtual desktops.
    pub fn spawn_primary_display() -> Result<Self, DesktopHostError> {
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("wust-workerw-host".to_owned())
            .spawn(move || {
                let thread_id = unsafe { GetCurrentThreadId() };
                match create_workerw_window() {
                    Ok(hwnd) => {
                        if ready_sender.send(Ok((hwnd as usize, thread_id))).is_err() {
                            unsafe {
                                DestroyWindow(hwnd);
                            }
                            return;
                        }
                        run_message_loop(hwnd);
                    }
                    Err(error) => {
                        let _ = ready_sender.send(Err(error));
                    }
                }
            })?;

        match ready_receiver.recv() {
            Ok(Ok((hwnd, thread_id))) => Ok(Self {
                hwnd,
                thread_id,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(DesktopHostError::Api(error))
            }
            Err(_) => {
                let _ = thread.join();
                Err(DesktopHostError::StartupChannelClosed)
            }
        }
    }

    /// Returns the native HWND as an integer for a renderer's embedding option.
    pub fn native_handle(&self) -> usize {
        self.hwnd
    }

    /// Checks whether Explorer and the host HWND are still valid.
    pub fn is_valid(&self) -> bool {
        unsafe { IsWindow(self.hwnd as HWND) != 0 }
    }
}

impl Drop for WorkerWHost {
    fn drop(&mut self) {
        let hwnd = self.hwnd as HWND;
        let posted = unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        if posted == 0 {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
        }

        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLOSE => {
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_DISPLAYCHANGE => {
            let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
            if width > 0 && height > 0 {
                unsafe {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        0,
                        0,
                        width,
                        height,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

unsafe extern "system" fn find_desktop_worker(top_level: HWND, parameter: LPARAM) -> i32 {
    let worker_window = unsafe { &mut *(parameter as *mut HWND) };
    let desktop_view =
        unsafe { FindWindowExW(top_level, null_mut(), DEF_VIEW_CLASS.as_ptr(), null()) };

    if !desktop_view.is_null() {
        *worker_window =
            unsafe { FindWindowExW(null_mut(), top_level, WORKER_W_CLASS.as_ptr(), null()) };
        if !worker_window.is_null() {
            return 0;
        }
    }

    1
}

fn locate_desktop_worker() -> Result<HWND, String> {
    let progman = unsafe { FindWindowW(PROGMAN_CLASS.as_ptr(), null()) };
    if progman.is_null() {
        return Err("Could not locate the Windows Progman desktop window.".to_owned());
    }

    // Explorer's 0x052C message is undocumented. Try known parameter pairs
    // with a bounded timeout rather than assuming one shell layout.
    for (wparam, lparam) in [(0xD, 0), (0xD, 1), (0, 0)] {
        let mut message_result = 0usize;
        let sent = unsafe {
            SendMessageTimeoutW(
                progman,
                WM_SPAWN_WORKER,
                wparam as WPARAM,
                lparam as LPARAM,
                0,
                1000,
                &mut message_result,
            )
        };
        if sent == 0 {
            eprintln!(
                "Wust: Explorer WorkerW discovery message timed out (wParam={wparam:#x}, lParam={lparam:#x})."
            );
        }
    }

    let mut worker_window: HWND = null_mut();
    unsafe {
        EnumWindows(
            Some(find_desktop_worker),
            (&mut worker_window as *mut HWND) as LPARAM,
        );
    }
    if !worker_window.is_null() && unsafe { IsWindow(worker_window) } != 0 {
        return Ok(worker_window);
    }

    let child_worker = unsafe {
        FindWindowExW(
            progman,
            null_mut(),
            WORKER_W_CLASS.as_ptr(),
            null(),
        )
    };
    if !child_worker.is_null() && unsafe { IsWindow(child_worker) } != 0 {
        return Ok(child_worker);
    }

    Err(
        "Could not locate a compatible WorkerW desktop host (classic SHELLDLL_DefView sibling or direct Progman child)."
            .to_owned(),
    )
}

fn create_workerw_window() -> Result<HWND, String> {
    let instance = unsafe { GetModuleHandleW(null()) };
    if instance.is_null() {
        return Err(format!(
            "GetModuleHandleW failed with Win32 error {}.",
            unsafe { GetLastError() }
        ));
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

    if unsafe { RegisterClassW(&class) } == 0 {
        let error = unsafe { GetLastError() };
        if error != ERROR_CLASS_ALREADY_EXISTS {
            return Err(format!("RegisterClassW failed with Win32 error {error}."));
        }
    }

    let parent = locate_desktop_worker()?;
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return Err("Could not determine primary display dimensions.".to_owned());
    }

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            WINDOW_CLASS.as_ptr(),
            WINDOW_CLASS.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            width,
            height,
            parent,
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err(format!(
            "CreateWindowExW failed with Win32 error {}.",
            unsafe { GetLastError() }
        ));
    }

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
    }

    Ok(hwnd)
}

fn run_message_loop(hwnd: HWND) {
    let mut message: MSG = unsafe { std::mem::zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }

        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    if unsafe { IsWindow(hwnd) } != 0 {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}
