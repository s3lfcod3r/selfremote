//! Memory both this program and the X server can see, so that pictures need no trip through a socket.
use x11rb::protocol::shm::{ConnectionExt as _, Seg};
use x11rb::rust_connection::RustConnection;
use x11rb::connection::Connection;

pub struct SharedMemory { pub segment: Seg, start: *mut u8, size: usize }

// SAFETY: the pointer belongs to this object alone.
unsafe impl Send for SharedMemory {}

impl SharedMemory {
    pub fn new(c: &RustConnection, size: usize) -> Option<Self> {
        // SAFETY: every result is checked. IPC_RMID frees the memory once both sides have let go.
        let (id, start) = unsafe {
            let id = libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600);
            if id < 0 {
                return None;
            }
            (id, libc::shmat(id, std::ptr::null(), 0))
        };
        let is_mapped = start as isize != -1;
        let segment = c.generate_id().ok()?;
        let is_shared = is_mapped && c.shm_attach(segment, id as u32, false).is_ok_and(|cookie| cookie.check().is_ok());
        // SAFETY: as above.
        unsafe {
            libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut());
            if is_mapped && !is_shared {
                libc::shmdt(start);
            }
        }
        is_shared.then_some(Self { segment, start: start.cast(), size })
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: mapped until Drop. The X server only writes while this thread waits for it.
        unsafe { std::slice::from_raw_parts(self.start, self.size) }
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        // SAFETY: mapped in new().
        unsafe { libc::shmdt(self.start.cast()) };
    }
}
