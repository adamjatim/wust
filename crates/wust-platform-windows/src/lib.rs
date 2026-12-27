#[cfg(windows)]
use std::path::{Path, PathBuf};

use thiserror::Error;
#[cfg(windows)]
use wust_core::{
    render_wallpaper, FocalPoint, StaticWallpaperBackend, WallpaperPlacement,
    WallpaperPlatformError,
};

#[derive(Debug, Error)]
pub enum WallpaperError {
    #[error("This operation is only supported on Windows.")]
    UnsupportedPlatform,
    #[error("Could not determine the local application data directory.")]
    MissingLocalAppData,
    #[error("Filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image conversion failed: {0}")]
    Image(#[from] image::ImageError),
    #[error("Windows rejected the wallpaper update request.")]
    WindowsApi,
    #[error("Could not determine the primary display resolution.")]
    MissingDisplayResolution,
}

#[cfg(windows)]
impl From<WallpaperError> for WallpaperPlatformError {
    fn from(error: WallpaperError) -> Self {
        match error {
            WallpaperError::UnsupportedPlatform => Self::UnsupportedPlatform,
            WallpaperError::MissingLocalAppData => Self::MissingDirectory("LOCALAPPDATA"),
            WallpaperError::Io(io) => Self::Io(io),
            WallpaperError::Image(image) => Self::Image(image),
            WallpaperError::WindowsApi => {
                Self::Backend("Windows rejected the wallpaper update request.".to_owned())
            }
            WallpaperError::MissingDisplayResolution => Self::MissingDisplayResolution,
        }
    }
}

/// Static wallpaper backend implementation for Windows.
#[cfg(windows)]
pub struct WindowsWallpaperBackend;

#[cfg(windows)]
impl StaticWallpaperBackend for WindowsWallpaperBackend {
    fn primary_display_size(&self) -> Option<(u32, u32)> {
        primary_display_size()
    }

    fn apply_static_wallpaper(
        &self,
        source: &Path,
        placement: WallpaperPlacement,
        focal: FocalPoint,
    ) -> Result<PathBuf, WallpaperPlatformError> {
        apply_static_wallpaper_with_placement(source, placement, focal).map_err(Into::into)
    }
}

/// Returns the primary display dimensions when running on Windows.
#[cfg(windows)]
pub fn primary_display_size() -> Option<(u32, u32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    (width > 0 && height > 0).then_some((width as u32, height as u32))
}

/// Applies a wallpaper using Fill placement and a centered focal point.
#[cfg(windows)]
pub fn apply_static_wallpaper(source: &Path) -> Result<PathBuf, WallpaperError> {
    apply_static_wallpaper_with_placement(source, WallpaperPlacement::Fill, FocalPoint::default())
}

/// Renders the source to the primary display resolution before applying it.
///
/// The UI preview mirrors the renderer's placement and focal-point calculations
/// so the visible crop corresponds to the generated desktop image.
#[cfg(windows)]
pub fn apply_static_wallpaper_with_placement(
    source: &Path,
    placement: WallpaperPlacement,
    focal: FocalPoint,
) -> Result<PathBuf, WallpaperError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE,
        SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let local_app_data =
        std::env::var_os("LOCALAPPDATA").ok_or(WallpaperError::MissingLocalAppData)?;
    let cache_dir = PathBuf::from(local_app_data).join("Wust");
    std::fs::create_dir_all(&cache_dir)?;

    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return Err(WallpaperError::MissingDisplayResolution);
    }

    let source_image = image::open(source)?;
    let rendered = render_wallpaper(&source_image, width as u32, height as u32, placement, focal);
    let cached_path = cache_dir.join("wallpaper.bmp");
    rendered.save_with_format(&cached_path, image::ImageFormat::Bmp)?;

    let wide_path: Vec<u16> = cached_path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide_path.as_ptr().cast_mut().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };

    if result == 0 {
        return Err(WallpaperError::WindowsApi);
    }
    Ok(cached_path)
}

/// A Windows virtual desktop identified by its stable shell GUID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualDesktop {
    pub id: String,
    pub index: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualDesktopEvent {
    Created {
        desktop_id: String,
    },
    Destroyed {
        desktop_id: String,
        fallback_id: String,
    },
    Changed {
        old_id: String,
        new_id: String,
    },
    Renamed {
        desktop_id: String,
        name: String,
    },
    WallpaperChanged {
        desktop_id: String,
        path: String,
    },
    Reordered {
        desktop_id: String,
        old_index: i64,
        new_index: i64,
    },
}

#[derive(Debug, Error)]
pub enum VirtualDesktopError {
    #[error("Windows virtual desktop APIs are unavailable: {0}")]
    Api(String),
    #[error("Virtual desktop APIs are supported only on compatible Windows 11 builds.")]
    UnsupportedPlatform,
}

#[cfg(windows)]
mod virtual_desktop_windows {
    use std::sync::mpsc::{self, Receiver, TryRecvError};
    use std::thread::JoinHandle;

    use windows_core::GUID;

    use super::{VirtualDesktop, VirtualDesktopError, VirtualDesktopEvent};

    fn format_guid(id: GUID) -> String {
        format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            id.data1,
            id.data2,
            id.data3,
            id.data4[0],
            id.data4[1],
            id.data4[2],
            id.data4[3],
            id.data4[4],
            id.data4[5],
            id.data4[6],
            id.data4[7]
        )
    }

    fn stable_id(desktop: &winvd::Desktop) -> Result<String, VirtualDesktopError> {
        desktop
            .get_id()
            .map(format_guid)
            .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))
    }

    pub fn enumerate() -> Result<Vec<VirtualDesktop>, VirtualDesktopError> {
        let desktops = winvd::get_desktops()
            .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?;

        desktops
            .into_iter()
            .map(|desktop| {
                Ok(VirtualDesktop {
                    id: stable_id(&desktop)?,
                    index: desktop
                        .get_index()
                        .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?,
                    name: desktop.get_name().unwrap_or_else(|_| "Desktop".to_owned()),
                })
            })
            .collect()
    }

    pub fn current() -> Result<VirtualDesktop, VirtualDesktopError> {
        let desktop = winvd::get_current_desktop()
            .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?;

        Ok(VirtualDesktop {
            id: stable_id(&desktop)?,
            index: desktop
                .get_index()
                .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?,
            name: desktop.get_name().unwrap_or_else(|_| "Desktop".to_owned()),
        })
    }

    fn event_id(desktop: &winvd::Desktop) -> Option<String> {
        desktop.get_id().ok().map(format_guid)
    }

    fn convert_event(event: winvd::DesktopEvent) -> Option<VirtualDesktopEvent> {
        use winvd::DesktopEvent as Event;

        match event {
            Event::DesktopCreated(desktop) => Some(VirtualDesktopEvent::Created {
                desktop_id: event_id(&desktop)?,
            }),
            Event::DesktopDestroyed {
                destroyed,
                fallback,
            } => Some(VirtualDesktopEvent::Destroyed {
                desktop_id: event_id(&destroyed)?,
                fallback_id: event_id(&fallback)?,
            }),
            Event::DesktopChanged { new, old } => Some(VirtualDesktopEvent::Changed {
                old_id: event_id(&old)?,
                new_id: event_id(&new)?,
            }),
            Event::DesktopNameChanged(desktop, name) => Some(VirtualDesktopEvent::Renamed {
                desktop_id: event_id(&desktop)?,
                name,
            }),
            Event::DesktopWallpaperChanged(desktop, path) => {
                Some(VirtualDesktopEvent::WallpaperChanged {
                    desktop_id: event_id(&desktop)?,
                    path,
                })
            }
            Event::DesktopMoved {
                desktop,
                old_index,
                new_index,
            } => Some(VirtualDesktopEvent::Reordered {
                desktop_id: event_id(&desktop)?,
                old_index,
                new_index,
            }),
            Event::WindowChanged(_) => None,
        }
    }

    /// Owns the native notification thread. Dropping it stops and joins both workers.
    pub struct VirtualDesktopEventListener {
        receiver: Receiver<VirtualDesktopEvent>,
        native_listener: Option<winvd::DesktopEventThread>,
        mapper_thread: Option<JoinHandle<()>>,
    }

    impl VirtualDesktopEventListener {
        pub fn try_recv(&self) -> Result<VirtualDesktopEvent, TryRecvError> {
            self.receiver.try_recv()
        }
    }

    impl Drop for VirtualDesktopEventListener {
        fn drop(&mut self) {
            drop(self.native_listener.take());
            if let Some(mapper) = self.mapper_thread.take() {
                let _ = mapper.join();
            }
        }
    }

    pub fn listen() -> Result<VirtualDesktopEventListener, VirtualDesktopError> {
        let (native_sender, native_receiver) = mpsc::channel::<winvd::DesktopEvent>();
        let native_listener = winvd::listen_desktop_events(native_sender)
            .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?;
        let (sender, receiver) = mpsc::channel();

        let mapper_thread = std::thread::Builder::new()
            .name("wust-virtual-desktop-events".to_owned())
            .spawn(move || {
                while let Ok(event) = native_receiver.recv() {
                    if let Some(event) = convert_event(event) {
                        if sender.send(event).is_err() {
                            break;
                        }
                    }
                }
            })
            .map_err(|error| VirtualDesktopError::Api(format!("{error:?}")))?;

        Ok(VirtualDesktopEventListener {
            receiver,
            native_listener: Some(native_listener),
            mapper_thread: Some(mapper_thread),
        })
    }
}

#[cfg(windows)]
pub use virtual_desktop_windows::{
    current as current_virtual_desktop, enumerate as enumerate_virtual_desktops,
    listen as listen_virtual_desktop_events, VirtualDesktopEventListener,
};

#[cfg(windows)]
mod desktop_host;

#[cfg(windows)]
pub use desktop_host::{DesktopHostError, WorkerWHost};

#[cfg(windows)]
mod desktop_router;

#[cfg(windows)]
pub use desktop_router::{
    DesktopRouteReason, DesktopRouteUpdate, DesktopRouterError, VirtualDesktopHostRouter,
};
