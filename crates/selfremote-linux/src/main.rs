//! SelfRemote help program for Linux: shows a number, asks, and lets one person help.
mod block;
mod bridge;
mod cast;
mod chat;
mod clipboard;
mod comfort;
mod desk;
mod encoder;
mod facts;
mod input;
mod keys;
mod libs;
mod log;
mod pointer;
mod quality;
mod save;
mod session;
mod share;
mod single;
mod sound;
mod stream;
mod system;
mod texts;
mod ui;
mod voice;
mod workfolder;
mod x11;

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Somebody asked the program to end, or a second start asked the first window to come forward.
pub static SHOULD_QUIT: AtomicBool = AtomicBool::new(false);
pub static SHOULD_SHOW: AtomicBool = AtomicBool::new(false);
const QUIT_PATIENCE: Duration = Duration::from_secs(4);
/// Set for the second window that offers the log after a crash. It gets the lines through a pipe.
const AFTER_CRASH: &str = "SELFREMOTE_AFTER_CRASH";
const MOST_LOG: u64 = 1024 * 1024;

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("{}", texts::VERSION);
        return;
    }
    if std::env::var_os(AFTER_CRASH).is_some() {
        return after_crash();
    }
    if !single::claim("hilfe") {
        return;
    }
    log::watch_crashes();
    log::note(log::Event::Start);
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
        log::problem(log::Problem::NoServer, 0);
    }
    libs::load();
    // Whatever happens, nothing stays behind.
    let result = std::panic::catch_unwind(|| ui::run(server, false));
    workfolder::remove();
    let is_fine = matches!(result, Ok(Ok(())));
    if !is_fine {
        match result {
            Ok(Err(error)) => eprintln!("{}\n{error}", texts::start_failed()),
            _ => if let Err(error) = offer_log() { eprintln!("{error}") },
        }
    }
    std::process::exit((!is_fine).into());
}

/// The window is gone, and one process can only ever open one. So a new one offers the log.
fn offer_log() -> std::io::Result<()> {
    let mut child = std::process::Command::new("/proc/self/exe").env(AFTER_CRASH, "1").stdin(std::process::Stdio::piped()).spawn()?;
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(log::lines().as_bytes())?;
    }
    // The program file is only there as long as this process is.
    child.wait().map(|_| ())
}

fn after_crash() {
    std::env::remove_var(AFTER_CRASH);
    let mut lines = String::new();
    if std::io::stdin().take(MOST_LOG).read_to_string(&mut lines).is_ok() {
        log::restore(&lines);
    }
    libs::load();
    if let Err(error) = ui::run(None, true) {
        eprintln!("{error}");
    }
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
