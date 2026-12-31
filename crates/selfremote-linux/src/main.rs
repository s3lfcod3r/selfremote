//! SelfRemote help program for Linux: shows a number, asks, and lets one person help.
mod block;
mod bridge;
mod cast;
mod clipboard;
mod desk;
mod encoder;
mod input;
mod keys;
mod libs;
mod pointer;
mod quality;
mod session;
mod share;
mod single;
mod sound;
mod stream;
mod texts;
mod ui;
mod voice;
mod workfolder;
mod x11;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Somebody asked the program to end, or a second start asked the first window to come forward.
pub static SHOULD_QUIT: AtomicBool = AtomicBool::new(false);
pub static SHOULD_SHOW: AtomicBool = AtomicBool::new(false);
const QUIT_PATIENCE: Duration = Duration::from_secs(4);

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("{}", texts::VERSION);
        return;
    }
    if !single::claim() {
        return;
    }
    watch_signals();
    let folder = match workfolder::create() {
        Ok(folder) => folder,
        Err(error) => {
            eprintln!("no folder for temporary files: {error}");
            std::process::exit(1);
        }
    };
    bridge::set_folders(folder);
    bridge::set_device_name(&device_name());
    let server = block::apply(&block::own_file());
    if server.is_none() {
        eprintln!("{}", texts::no_server());
    }
    libs::load();
    // Whatever happens, nothing stays behind.
    let result = std::panic::catch_unwind(|| ui::run(server));
    workfolder::remove();
    let is_fine = matches!(result, Ok(Ok(())));
    if !is_fine {
        eprintln!("{}", texts::start_failed());
        if let Ok(Err(error)) = result { eprintln!("{error}") }
    }
    std::process::exit((!is_fine).into());
}

fn device_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|n| n.trim().to_string()).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "Linux".into())
}

/// Logging out or `kill` leaves nothing behind either.
fn watch_signals() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM]) else { return };
    std::thread::spawn(move || {
        if signals.forever().next().is_some() {
            SHOULD_QUIT.store(true, Ordering::Release);
            std::thread::sleep(QUIT_PATIENCE);
            workfolder::remove();
            std::process::exit(0);
        }
    });
}
