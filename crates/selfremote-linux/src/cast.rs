//! The screen under Wayland, delivered by PipeWire. See native/screencast.c.
use std::ffi::{c_int, c_void};
use std::os::fd::{IntoRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::bridge::Bridge;
use crate::pointer::{straight, PointerSender, Shape};
use crate::stream::{lock, Screen};

#[repr(C)]
struct Events {
    context: *mut c_void,
    picture: extern "C" fn(*mut c_void, *const u8, c_int, c_int, c_int),
    pointer: extern "C" fn(*mut c_void, c_int, c_int, c_int, c_int, c_int, c_int, *const u8),
    ended: extern "C" fn(*mut c_void),
}

extern "C" {
    fn sr_cast_open(fd: c_int, node: u32, events: *const Events) -> *mut u8;
    fn sr_cast_close(cast: *mut u8);
}

#[derive(Default)]
struct Picture { pixels: Vec<u8>, width: u32, height: u32 }

struct Inbox { picture: Mutex<Picture>, is_new: AtomicBool, pointer: Mutex<PointerSender> }

pub struct CastScreen { raw: *mut u8, inbox: Arc<Inbox>, shown: Picture, points: Option<(u32, u32)> }

impl CastScreen {
    pub fn open(fd: OwnedFd, node: u32, points: Option<(u32, u32)>, bridge: Arc<Bridge>) -> Option<Self> {
        let inbox = Arc::new(Inbox { picture: Mutex::default(), is_new: AtomicBool::new(false), pointer: Mutex::new(PointerSender::new(bridge)) });
        let events = Events { context: Arc::as_ptr(&inbox) as *mut c_void, picture: on_picture, pointer: on_pointer, ended: on_end };
        // SAFETY: the inbox outlives the stream, see Drop. The descriptor is handed over.
        let raw = unsafe { sr_cast_open(fd.into_raw_fd(), node, &events) };
        (!raw.is_null()).then(|| Self { raw, inbox, shown: Picture::default(), points })
    }
}

impl Drop for CastScreen {
    fn drop(&mut self) {
        // SAFETY: stops its thread before it returns, so no call reaches the inbox afterwards.
        unsafe { sr_cast_close(self.raw) };
    }
}

impl Screen for CastScreen {
    fn look(&mut self) -> bool {
        if !self.inbox.is_new.swap(false, Ordering::AcqRel) {
            return false;
        }
        std::mem::swap(&mut *lock(&self.inbox.picture), &mut self.shown);
        true
    }

    fn size(&self) -> Option<(u32, u32)> {
        (self.shown.width >= 64 && self.shown.height >= 64).then_some((self.shown.width & !1, self.shown.height & !1))
    }

    fn pixels(&self) -> (&[u8], usize) {
        (&self.shown.pixels, self.shown.width as usize * 4)
    }

    fn points(&self) -> (u32, u32) {
        self.points.unwrap_or((self.shown.width, self.shown.height))
    }

    fn greet(&mut self) {
        lock(&self.inbox.pointer).repeat();
    }
}

extern "C" fn on_picture(context: *mut c_void, bgrx: *const u8, stride: c_int, width: c_int, height: c_int) {
    // SAFETY: the C part has checked that the whole picture lies inside its buffer.
    let inbox = unsafe { &*(context as *const Inbox) };
    let (row, height) = (width as usize * 4, height as usize);
    let mut picture = lock(&inbox.picture);
    picture.pixels.resize(row * height, 0);
    for (y, line) in picture.pixels.chunks_exact_mut(row).enumerate() {
        line.copy_from_slice(unsafe { std::slice::from_raw_parts(bgrx.add(y * stride as usize), row) });
    }
    (picture.width, picture.height) = (width as u32, height as u32);
    drop(picture);
    inbox.is_new.store(true, Ordering::Release);
}

#[allow(clippy::too_many_arguments)]
extern "C" fn on_pointer(context: *mut c_void, hot_x: c_int, hot_y: c_int, width: c_int, height: c_int, stride: c_int, is_bgra: c_int, data: *const u8) {
    // SAFETY: as above.
    let inbox = unsafe { &*(context as *const Inbox) };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height as usize {
        let line = unsafe { std::slice::from_raw_parts(data.add(y * stride as usize), width as usize * 4) };
        rgba.extend(line.chunks_exact(4).flat_map(|p| if is_bgra != 0 { straight(p[2], p[1], p[0], p[3]) } else { straight(p[0], p[1], p[2], p[3]) }));
    }
    let shape = Shape { width: width as u32, height: height as u32, hot: (hot_x.max(0) as u32, hot_y.max(0) as u32), rgba };
    lock(&inbox.pointer).send("", &shape);
}

/// The desktop tells the same over D-Bus, see share.rs.
extern "C" fn on_end(_: *mut c_void) {}
