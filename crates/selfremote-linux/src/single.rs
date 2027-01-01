//! One window per person. The name exists in memory only, no file stays behind.
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::sync::atomic::Ordering;

use crate::SHOULD_SHOW;

/// `program`: part of the name. False when the program already runs; its window comes forward then.
pub fn claim(program: &str) -> bool {
    // SAFETY: always succeeds.
    let name = format!("selfremote-{program}-{}", unsafe { libc::getuid() });
    let Ok(address) = SocketAddr::from_abstract_name(name) else { return true };
    match UnixListener::bind_addr(&address) {
        Ok(listener) => {
            std::thread::spawn(move || for _ in listener.incoming().flatten() { SHOULD_SHOW.store(true, Ordering::Release) });
            true
        }
        Err(_) => UnixStream::connect_addr(&address).is_err(),
    }
}
