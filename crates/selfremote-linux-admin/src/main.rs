//! SelfRemote admin program for Linux: only the owner of the server gets to other computers with it.
#[path = "../../selfremote-linux/src/block.rs"]
mod block;
mod bridge;
#[path = "../../selfremote-linux/src/chat.rs"]
mod chat;
#[path = "../../selfremote-linux/src/comfort.rs"]
mod comfort;
mod desk;
mod files;
#[path = "../../selfremote-linux/src/libs.rs"]
mod libs;
mod log;
mod logic;
#[path = "../../selfremote-linux/src/save.rs"]
mod save;
mod session;
#[path = "../../selfremote-linux/src/single.rs"]
mod single;
mod sound;
mod store;
#[path = "../../selfremote-linux/src/system.rs"]
mod system;
mod terminal;
mod texts;
mod ui;
mod video;
mod wire;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bridge::Core;
use log::Problem;
use ui::Start;

/// Somebody asked the program to end, or a second start asked the first window to come forward.
pub static SHOULD_QUIT: AtomicBool = AtomicBool::new(false);
pub static SHOULD_SHOW: AtomicBool = AtomicBool::new(false);
const QUIT_PATIENCE: Duration = Duration::from_secs(4);

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("{}", texts::VERSION);
        return;
    }
    if !single::claim("admin") {
        return;
    }
    log::watch_crashes();
    log::note(log::Event::Start);
    watch_signals();
    libs::load();
    if let Err(error) = ui::run(prepare()) {
        eprintln!("{}\n{error}", texts::start_failed());
        std::process::exit(1);
    }
}

fn prepare() -> Start {
    let Some(server) = block::apply(&block::own_file()) else {
        eprintln!("{}", texts::no_server());
        log::problem(Problem::NoServer, 0);
        return Start::NoServer;
    };
    let folder: PathBuf = match store::folder(&server) {
        Ok(folder) => folder,
        Err(error) => {
            log::problem(Problem::Storage, error.raw_os_error().unwrap_or(0));
            return Start::NoStorage;
        }
    };
    let core = Core::start(&folder, &device_name()).filter(|core| !core.identity().0.is_empty());
    store::protect(&folder);
    match core {
        Some(core) => Start::Ready { server, folder, core: Arc::new(core) },
        None => {
            log::problem(Problem::Core, 0);
            Start::NoStorage
        }
    }
}

fn device_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|n| n.trim().to_string()).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "Linux".into())
}

fn watch_signals() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM]) else { return };
    std::thread::spawn(move || {
        if signals.forever().next().is_some() {
            SHOULD_QUIT.store(true, Ordering::Release);
            std::thread::sleep(QUIT_PATIENCE);
            std::process::exit(0);
        }
    });
}
