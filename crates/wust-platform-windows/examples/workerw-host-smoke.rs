#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io;

    use wust_platform_windows::WorkerWHost;

    let host = WorkerWHost::spawn_primary_display()?;
    println!(
        "WorkerW host created (HWND={:#x}, valid={}).",
        host.native_handle(),
        host.is_valid()
    );
    println!("The child surface should be behind desktop icons.");
    println!("Press Enter to close the host cleanly.");

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    drop(host);

    println!("WorkerW host shut down cleanly.");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The WorkerW host smoke example is supported only on Windows.");
}
