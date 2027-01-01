//! Pictures of one screen. The pointer is not part of them, see pointer.rs.
use std::sync::Arc;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder};
use x11rb::rust_connection::RustConnection;

use super::memory::SharedMemory;
use super::{monitors, pick, Area, Monitor, Target};
use crate::stream::Screen;

const LOOK_FOR_CHANGES: Duration = Duration::from_secs(1);
const ALL_PLANES: u32 = !0;

enum Picture { Shared([SharedMemory; 2]), Copied([Vec<u8>; 2]) }

pub struct X11Screen {
    connection: RustConnection,
    root: u32,
    area: Area,
    target: Arc<Target>,
    wanted: u32,
    known: Vec<Monitor>,
    on_change: Box<dyn Fn() + Send>,
    picture: Picture,
    current: usize,
    has_picture: bool,
    checked: Instant,
}

impl X11Screen {
    /// `on_change`: screens came, went or moved.
    pub fn open(target: Arc<Target>, on_change: Box<dyn Fn() + Send>) -> Option<Self> {
        let (connection, number) = RustConnection::connect(None).ok()?;
        let setup = connection.setup();
        let root = setup.roots[number].root;
        let depth = setup.roots[number].root_depth;
        let has_four_bytes = setup.pixmap_formats.iter().any(|f| f.depth == depth && f.bits_per_pixel == 32);
        if !has_four_bytes || setup.image_byte_order != ImageOrder::LSB_FIRST {
            return None;
        }
        let (wanted, known) = (target.wanted(), monitors(&connection, root)?);
        let area = pick(&known, wanted)?.area;
        target.set_place(Some(area));
        let picture = new_picture(&connection, area);
        Some(Self { connection, root, area, target, wanted, known, on_change, picture, current: 0, has_picture: false, checked: Instant::now() })
    }

    /// The person may have changed the resolution or plugged in another screen, or the other side wants to see another one.
    fn follow_screen(&mut self) {
        (self.checked, self.wanted) = (Instant::now(), self.target.wanted());
        let Some(all) = monitors(&self.connection, self.root) else { return };
        let Some(area) = pick(&all, self.wanted).map(|m| m.area) else { return };
        self.target.set_place(Some(area));
        if all != self.known {
            self.known = all;
            (self.on_change)();
        }
        if area == self.area {
            return;
        }
        if (area.width, area.height) != (self.area.width, self.area.height) {
            self.release();
            self.picture = new_picture(&self.connection, area);
        }
        (self.area, self.has_picture) = (area, false);
    }

    fn release(&self) {
        if let Picture::Shared(both) = &self.picture {
            for memory in both {
                let _ = self.connection.shm_detach(memory.segment);
            }
            let _ = self.connection.flush();
        }
    }

    fn take(&mut self, into: usize) -> Option<()> {
        let Area { x, y, width, height } = self.area;
        let (x, y, w, h) = (x as i16, y as i16, width as u16, height as u16);
        match &mut self.picture {
            Picture::Shared(both) => {
                self.connection.shm_get_image(self.root, x, y, w, h, ALL_PLANES, ImageFormat::Z_PIXMAP.into(), both[into].segment, 0)
                    .ok()?.reply().ok()?;
            }
            Picture::Copied(both) => {
                let data = self.connection.get_image(ImageFormat::Z_PIXMAP, self.root, x, y, w, h, ALL_PLANES).ok()?.reply().ok()?.data;
                both[into] = Some(data).filter(|d| d.len() == size_of(self.area))?;
            }
        }
        Some(())
    }

    fn bytes(&self, which: usize) -> &[u8] {
        match &self.picture {
            Picture::Shared(both) => both[which].bytes(),
            Picture::Copied(both) => &both[which],
        }
    }
}

fn size_of(area: Area) -> usize {
    area.width as usize * area.height as usize * 4
}

fn new_picture(c: &RustConnection, area: Area) -> Picture {
    let size = size_of(area);
    match (SharedMemory::new(c, size), SharedMemory::new(c, size)) {
        (Some(a), Some(b)) => Picture::Shared([a, b]),
        _ => Picture::Copied([vec![0; size], vec![0; size]]),
    }
}

impl Screen for X11Screen {
    fn look(&mut self) -> bool {
        if self.checked.elapsed() >= LOOK_FOR_CHANGES || self.target.wanted() != self.wanted {
            self.follow_screen();
        }
        let next = 1 - self.current;
        if self.take(next).is_none() {
            // The size changed in between.
            self.follow_screen();
            return false;
        }
        let is_new = !self.has_picture || self.bytes(next) != self.bytes(self.current);
        self.current = next;
        self.has_picture = true;
        is_new
    }

    fn size(&self) -> Option<(u32, u32)> {
        self.has_picture.then_some((self.area.width, self.area.height))
    }

    fn pixels(&self) -> (&[u8], usize) {
        (self.bytes(self.current), self.area.width as usize * 4)
    }

    fn points(&self) -> (u32, u32) {
        (self.area.width, self.area.height)
    }
}

impl Drop for X11Screen {
    fn drop(&mut self) {
        self.release();
        self.target.set_place(None);
    }
}
