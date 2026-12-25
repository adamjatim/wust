#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        env,
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };
    use wust_media::{
        PlaybackCommand, PlaybackConfig, PlaybackController, PlaybackEvent, PresentationTarget,
        VideoLayout,
    };
    use wust_platform_windows::WorkerWHost;

    let mut args = env::args_os().skip(1);
    let media = args
        .next()
        .map(PathBuf::from)
        .ok_or("usage: live-wallpaper-smoke <media-file> [runtime-seconds]")?;
    let runtime_seconds = args
        .next()
        .map(|value| value.to_string_lossy().parse::<u64>())
        .transpose()?
        .unwrap_or(120);

    if !media.is_file() {
        return Err(format!("media file does not exist: {}", media.display()).into());
    }

    let host = WorkerWHost::spawn_primary_display()?;
    println!("WorkerW host ready: HWND={}", host.native_handle());

    let library_path = env::var_os("WUST_LIBMPV_PATH").map(PathBuf::from);
    let mut player = PlaybackController::spawn(PlaybackConfig {
        library_path,
        target: PresentationTarget::NativeWindow(host.native_handle()),
        muted: true,
        looping: true,
        video_layout: VideoLayout::default(),
    })?;

    player.send(PlaybackCommand::Load(media.clone()))?;
    println!(
        "Live wallpaper smoke started: {} (muted, looping, {runtime_seconds}s)",
        media.display()
    );

    let deadline = Instant::now() + Duration::from_secs(runtime_seconds);
    let mut file_loaded = false;
    let mut failure = None;

    while Instant::now() < deadline {
        loop {
            match player.try_recv() {
                Ok(PlaybackEvent::EngineReady {
                    api_major,
                    api_minor,
                }) => {
                    println!("libmpv client API: {api_major}.{api_minor}");
                }
                Ok(PlaybackEvent::StartFile) => println!("event: start-file"),
                Ok(PlaybackEvent::FileLoaded) => {
                    file_loaded = true;
                    println!("event: file-loaded");
                }
                Ok(PlaybackEvent::VideoReconfigured) => println!("event: video-reconfig"),
                Ok(PlaybackEvent::PlaybackRestarted) => println!("event: playback-restart"),
                Ok(PlaybackEvent::PositionChanged { seconds }) => {
                    println!("event: position={seconds:.3}s");
                }
                Ok(PlaybackEvent::PositionQueried {
                    request_id,
                    seconds,
                }) => {
                    println!("event: position-query#{request_id}={seconds:.3}s");
                }
                Ok(PlaybackEvent::DesktopTransitionTiming {
                    teardown_ms,
                    spawn_ms,
                    first_frame_ms,
                }) => {
                    println!("event: desktop-transition teardown={teardown_ms}ms spawn={spawn_ms}ms first-frame={first_frame_ms}ms");
                }
                Ok(PlaybackEvent::EndFile) => println!("event: end-file"),
                Ok(PlaybackEvent::Error { operation, message }) => {
                    failure = Some(format!("{operation}: {message}"));
                    break;
                }
                Ok(PlaybackEvent::ShutdownComplete) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    failure = Some("playback worker disconnected".to_owned());
                    break;
                }
            }
        }

        if failure.is_some() {
            break;
        }
        if !host.is_valid() {
            failure = Some("WorkerW host HWND became invalid".to_owned());
            break;
        }
        thread::sleep(Duration::from_millis(40));
    }

    // Player teardown must finish before the WorkerW HWND is destroyed.
    player.shutdown();
    drop(host);

    if let Some(error) = failure {
        return Err(error.into());
    }
    if !file_loaded {
        return Err("libmpv did not report file-loaded before the runtime limit".into());
    }

    println!("PASS: live wallpaper session stopped and the WorkerW host was released.");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("live-wallpaper-smoke is supported only on Windows.");
}
