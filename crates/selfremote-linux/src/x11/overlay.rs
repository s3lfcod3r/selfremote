//! A window over the shown screen for what the other person draws. Clicks go through it, and it stays below the own window.
//! With a compositor it is see-through. Without one it has the shape of the lines.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, ImageFormat, MapState, PropMode,
    Rectangle, StackMode, VisualClass, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::ink::Ink;
use super::{Area, Target};

/// The window of this program. Nothing may cover the button that ends the session.
static OWN_WINDOW: AtomicU32 = AtomicU32::new(0);
/// Other windows come to the front. This is how often the order is looked at.
const ORDER_PAUSE: Duration = Duration::from_millis(250);
const IDLE: Duration = Duration::from_secs(3600);
/// From here on a pixel belongs to the shape.
const SOLID: u8 = 128;
const MOST_RECTANGLES: usize = 4000;
const PUT_IMAGE_HEAD: usize = 64;
const MOST_WAITING: usize = 256;

pub fn remember_own_window(window: u32) {
    OWN_WINDOW.store(window, Ordering::Relaxed);
}

/// Without this a window would take the clicks of the person.
pub fn can_draw() -> bool {
    let Ok((c, _)) = RustConnection::connect(None) else { return false };
    c.shape_query_version().ok().and_then(|v| v.reply().ok()).is_some_and(|v| (v.major_version, v.minor_version) >= (1, 1))
}

enum Order { Stroke { id: u32, points: Vec<f32>, is_done: bool }, Clear, Quit }

pub struct Overlay { orders: SyncSender<Order>, thread: Option<JoinHandle<()>> }

impl Overlay {
    pub fn start(target: Arc<Target>) -> Self {
        let (orders, receiver) = sync_channel(MOST_WAITING);
        let thread = std::thread::Builder::new().name("drawing".into()).spawn(move || Painter { target, sheet: None }.run(&receiver));
        Self { orders, thread: thread.ok() }
    }

    /// Somebody who draws faster than this computer paints loses a part of the line.
    pub fn stroke(&self, id: u32, points: Vec<f32>, is_done: bool) {
        let _ = self.orders.try_send(Order::Stroke { id, points, is_done });
    }

    pub fn clear(&self) {
        let _ = self.orders.send(Order::Clear);
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Painter { target: Arc<Target>, sheet: Option<(Ink, Sheet)> }

impl Painter {
    fn run(mut self, orders: &Receiver<Order>) {
        loop {
            let now = Instant::now();
            let wait = self.sheet.as_ref().map_or(IDLE, |(ink, _)| ink.next(now).map_or(ORDER_PAUSE, |at| at.saturating_duration_since(now).min(ORDER_PAUSE)));
            match orders.recv_timeout(wait) {
                Ok(Order::Stroke { id, points, is_done }) => self.stroke(id, &points, is_done),
                Ok(Order::Clear) => self.sheet = None,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Order::Quit) | Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.refresh().is_none() {
                self.sheet = None;
            }
        }
    }

    fn stroke(&mut self, id: u32, points: &[f32], is_done: bool) {
        let Some(area) = self.target.place() else { return };
        if self.sheet.as_ref().is_none_or(|(_, sheet)| sheet.area != area) {
            self.sheet = Sheet::open(area).map(|sheet| (Ink::new(area.width, area.height), sheet));
        }
        let Some((ink, sheet)) = &mut self.sheet else { return };
        if let Some(part) = ink.add(id, points, is_done, Instant::now()) {
            sheet.show(ink, part);
        }
    }

    /// None when the window is not needed any more, or broken.
    fn refresh(&mut self) -> Option<()> {
        let Some((ink, sheet)) = &mut self.sheet else { return Some(()) };
        if self.target.place() != Some(sheet.area) {
            return None;
        }
        if let Some(part) = ink.fade(Instant::now()) {
            sheet.show(ink, part);
        }
        if ink.is_empty() {
            return None;
        }
        while let Some(event) = sheet.c.poll_for_event().ok()? {
            if let Event::Expose(e) = event {
                sheet.show(ink, Area { x: e.x.into(), y: e.y.into(), width: e.width.into(), height: e.height.into() });
            }
        }
        if sheet.ordered.elapsed() >= ORDER_PAUSE {
            sheet.keep_order()?;
        }
        sheet.c.flush().ok()
    }
}

struct Sheet { c: RustConnection, root: u32, window: u32, gc: u32, depth: u8, area: Area, is_glass: bool, ordered: Instant }

impl Sheet {
    fn open(area: Area) -> Option<Self> {
        let (c, number) = RustConnection::connect(None).ok()?;
        let screen = &c.setup().roots[number];
        let (root, root_depth, root_visual) = (screen.root, screen.root_depth, screen.root_visual);
        let clear = screen.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| &d.visuals)
            .find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xFF_0000).map(|v| v.visual_id);
        let compositor = c.intern_atom(false, format!("_NET_WM_CM_S{number}").as_bytes()).ok()?.reply().ok()?.atom;
        let has_compositor = c.get_selection_owner(compositor).ok()?.reply().ok()?.owner != x11rb::NONE;
        let glass = clear.filter(|_| has_compositor);
        let (depth, visual) = glass.map_or((root_depth, root_visual), |v| (32, v));
        let (window, gc, colors) = (c.generate_id().ok()?, c.generate_id().ok()?, c.generate_id().ok()?);
        c.create_colormap(ColormapAlloc::NONE, colors, root, visual).ok()?;
        let look = CreateWindowAux::new().override_redirect(1).background_pixel(0).border_pixel(0).colormap(colors).event_mask(EventMask::EXPOSURE);
        c.create_window(depth, window, root, area.x as i16, area.y as i16, area.width as u16, area.height as u16, 0, WindowClass::INPUT_OUTPUT, visual, &look)
            .ok()?.check().ok()?;
        c.create_gc(gc, window, &CreateGCAux::new()).ok()?;
        let mut sheet = Self { c, root, window, gc, depth, area, is_glass: glass.is_some(), ordered: Instant::now() };
        sheet.describe()?;
        // Before it is shown: no click may ever land on it.
        sheet.c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &[]).ok()?.check().ok()?;
        if !sheet.is_glass {
            sheet.c.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, window, 0, 0, &[]).ok()?.check().ok()?;
        }
        sheet.keep_order()?;
        sheet.c.map_window(window).ok()?;
        sheet.c.sync().ok()?;
        Some(sheet)
    }

    /// Compositors give a notice no shadow and no animation that would get into the way.
    fn describe(&self) -> Option<()> {
        let atom = |name: &str| Some(self.c.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom);
        self.c.change_property8(PropMode::REPLACE, self.window, AtomEnum::WM_NAME, AtomEnum::STRING, b"SelfRemote").ok()?;
        self.c.change_property8(PropMode::REPLACE, self.window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"selfremote-drawing\0SelfRemote\0").ok()?;
        self.c.change_property32(PropMode::REPLACE, self.window, atom("_NET_WM_WINDOW_TYPE")?, AtomEnum::ATOM, &[atom("_NET_WM_WINDOW_TYPE_NOTIFICATION")?]).ok()?;
        Some(())
    }

    /// Directly below the own window, or on top while that is not to be seen.
    fn keep_order(&mut self) -> Option<()> {
        self.ordered = Instant::now();
        let all = self.c.query_tree(self.root).ok()?.reply().ok()?.children;
        let place = |window: u32| all.iter().position(|w| *w == window);
        let own = self.own_frame().and_then(|frame| Some((frame, place(frame)?)));
        let now = place(self.window)?;
        let order = match own {
            Some((_, at)) if now + 1 == at => return Some(()),
            None if now + 1 == all.len() => return Some(()),
            Some((frame, _)) => ConfigureWindowAux::new().sibling(frame).stack_mode(StackMode::BELOW),
            None => ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        };
        self.c.configure_window(self.window, &order).ok()?;
        self.c.flush().ok()
    }

    /// Window managers put a window into a frame of theirs.
    fn own_frame(&self) -> Option<u32> {
        let mut window = Some(OWN_WINDOW.load(Ordering::Relaxed)).filter(|w| *w != 0)?;
        loop {
            let parent = self.c.query_tree(window).ok()?.reply().ok()?.parent;
            if parent == self.root || parent == x11rb::NONE {
                break;
            }
            window = parent;
        }
        let state = self.c.get_window_attributes(window).ok()?.reply().ok()?.map_state;
        (state == MapState::VIEWABLE).then_some(window)
    }

    fn show(&self, ink: &Ink, part: Area) -> Option<()> {
        let picture = ink.paint(part)?;
        if !self.is_glass {
            // What stays is never taken away in between, so nothing flickers.
            for (change, is_solid) in [(SO::SUBTRACT, false), (SO::UNION, true)] {
                for some in runs(&picture, part, is_solid).chunks(MOST_RECTANGLES) {
                    self.c.shape_rectangles(change, SK::BOUNDING, ClipOrdering::UNSORTED, self.window, 0, 0, some).ok()?;
                }
            }
        }
        let bytes: Vec<u8> = picture.data().chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let row = part.width as usize * 4;
        let rows = ((self.c.maximum_request_bytes() - PUT_IMAGE_HEAD) / row).max(1);
        for (i, some) in bytes.chunks(rows * row).enumerate() {
            let (y, height) = (part.y + (i * rows) as i32, some.len() / row);
            self.c.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, part.width as u16, height as u16, part.x as i16, y as i16, 0, self.depth, some).ok()?;
        }
        self.c.flush().ok()
    }
}

/// Every run of painted pixels, row by row, or every gap between them.
fn runs(picture: &Pixmap, part: Area, is_solid: bool) -> Vec<Rectangle> {
    let mut runs = Vec::new();
    for (y, row) in picture.pixels().chunks_exact(part.width as usize).enumerate() {
        let mut x = 0;
        while x < row.len() {
            let length = row[x..].iter().take_while(|p| (p.alpha() >= SOLID) == is_solid).count();
            if length > 0 {
                runs.push(Rectangle { x: (part.x as usize + x) as i16, y: (part.y as usize + y) as i16, width: length as u16, height: 1 });
            }
            x += length + 1;
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_follows_what_is_painted() {
        let mut ink = Ink::new(1000, 1000);
        let part = ink.add(1, &[0.5, 0.5], true, Instant::now()).unwrap();
        let picture = ink.paint(part).unwrap();
        let solid = runs(&picture, part, true);
        assert!(solid.iter().all(|r| r.width <= 18 && (490..=510).contains(&r.y) && (488..=510).contains(&r.x)), "{solid:?}");
        assert!((15..=19).contains(&solid.len()), "{}", solid.len());
        let covered: u32 = solid.iter().chain(&runs(&picture, part, false)).map(|r| u32::from(r.width)).sum();
        assert_eq!(covered, part.width * part.height);
    }
}
