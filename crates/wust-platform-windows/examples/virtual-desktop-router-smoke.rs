//! Windows-only smoke harness for the production virtual desktop host router.
//!
//! This creates a WorkerW child host with a placeholder media assignment. It does
//! not attach a renderer or play media; use it to inspect desktop event delivery,
//! route generations, HWND creation, and deterministic shutdown.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::{Duration, Instant};

    use wust_core::VirtualDesktopSettings;
    use wust_platform_windows::VirtualDesktopHostRouter;

    let mut settings = VirtualDesktopSettings::default();
    settings.set_global_media(Some("router-smoke-placeholder".to_owned()));

    let mut router = VirtualDesktopHostRouter::start(settings)?;
    let initial = router.current_route();
    println!(
        "Initial route: desktop={} index={} media={:?} hwnd={:?} generation={}",
        initial.desktop.id,
        initial.desktop.index,
        initial.media_id,
        initial.host_handle,
        initial.generation
    );

    println!("Switch Windows virtual desktops manually during the next 60 seconds.");
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        match router.poll() {
            Ok(Some(update)) => {
                println!(
                    "Route changed: reason={:?} desktop={} index={} mode={:?} media={:?} hwnd={:?} generation={}",
                    update.reason,
                    update.desktop.id,
                    update.desktop.index,
                    update.mode,
                    update.media_id,
                    update.host_handle,
                    update.generation
                );
                // This harness has no renderer attached, so it can acknowledge
                // the transition immediately and release the previous HWND.
                println!(
                    "Retired hosts before acknowledgement: {}",
                    router.retired_host_count()
                );
                router.release_retired_hosts();
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("Router polling failed: {error}");
                return Err(Box::new(error));
            }
        }

        std::thread::sleep(Duration::from_millis(100));
    }

    drop(router);
    println!("Router stopped cleanly.");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("The virtual desktop host router smoke harness is supported on Windows only.");
}
