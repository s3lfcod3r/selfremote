//! The classic display server. Parts of the input follow the Linux host of OpenUU (MIT), see LICENSE.
mod ink;
mod input;
mod keymap;
mod memory;
mod overlay;
mod pointer;
mod screen;

pub use input::X11Input;
pub use overlay::{can_draw, remember_own_window, Overlay};
pub use pointer::PointerWatch;
pub use screen::X11Screen;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask};
use x11rb::rust_connection::RustConnection;

use crate::stream::lock;

/// A part of the desktop in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }

/// A screen that can be shown. The id stays the same as long as it is plugged in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Monitor { pub id: u32, pub name: String, pub area: Area, pub is_main: bool }

/// Which screen the other side wants to see, 0 for the first one, and where the shown one is.
#[derive(Default)]
pub struct Target { wanted: AtomicU32, place: Mutex<Option<Area>> }

impl Target {
    pub fn wanted(&self) -> u32 {
        self.wanted.load(Ordering::Acquire)
    }

    pub fn place(&self) -> Option<Area> {
        *lock(&self.place)
    }

    fn set_place(&self, area: Option<Area>) {
        *lock(&self.place) = area;
    }

    /// The mouse belongs to the new screen at once, its picture follows.
    pub fn choose(&self, monitor: &Monitor) {
        self.wanted.store(monitor.id, Ordering::Release);
        if let Some(place) = lock(&self.place).as_mut() {
            *place = monitor.area;
        }
    }
}

/// Every screen, or everything as one when there is no information about screens.
fn monitors(c: &RustConnection, root: u32) -> Option<Vec<Monitor>> {
    let whole = c.get_geometry(root).ok()?.reply().ok()?;
    let whole = Area { x: 0, y: 0, width: whole.width.into(), height: whole.height.into() };
    let found = c.randr_get_monitors(root, true).ok().and_then(|m| m.reply().ok()).map(|m| m.monitors).unwrap_or_default();
    let mut all: Vec<Monitor> = Vec::new();
    for m in found {
        let area = Area { x: m.x.into(), y: m.y.into(), width: m.width.into(), height: m.height.into() };
        let Some(area) = overlap(area, whole).and_then(usable) else { continue };
        // Two screens with the same picture are one.
        if let Some(same) = all.iter_mut().find(|o| o.area == area) {
            same.is_main |= m.primary;
            continue;
        }
        let name = c.get_atom_name(m.name).ok().and_then(|n| n.reply().ok()).map(|n| String::from_utf8_lossy(&n.name).into_owned()).unwrap_or_default();
        all.push(Monitor { id: m.name, name, area, is_main: m.primary });
    }
    if all.is_empty() {
        all.push(Monitor { id: 0, name: String::new(), area: usable(whole)?, is_main: true });
    }
    if !all.iter().any(|m| m.is_main) {
        all[0].is_main = true;
    }
    Some(all)
}

/// The encoder needs even numbers.
fn usable(area: Area) -> Option<Area> {
    Some(Area { width: area.width & !1, height: area.height & !1, ..area }).filter(|a| a.width >= 64 && a.height >= 64)
}

/// The wanted screen, or the first one when it is gone.
pub fn pick(all: &[Monitor], wanted: u32) -> Option<&Monitor> {
    all.iter().find(|m| m.id == wanted).or_else(|| all.iter().find(|m| m.is_main)).or(all.first())
}

pub fn screens() -> Vec<Monitor> {
    let Ok((c, number)) = RustConnection::connect(None) else { return Vec::new() };
    monitors(&c, c.setup().roots[number].root).unwrap_or_default()
}

/// The first screen without panels, for placing the own window.
pub fn work_area() -> Option<Area> {
    let (c, number) = RustConnection::connect(None).ok()?;
    let root = c.setup().roots[number].root;
    let screen = pick(&monitors(&c, root)?, 0)?.area;
    let atom = c.intern_atom(true, b"_NET_WORKAREA").ok()?.reply().ok()?.atom;
    let found = c.get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok()?;
    let v: Vec<u32> = found.value32().map(Iterator::collect).unwrap_or_default();
    match v[..] {
        [x, y, width, height] => overlap(screen, Area { x: x as i32, y: y as i32, width, height }).or(Some(screen)),
        _ => Some(screen),
    }
}

const ALL_WORKSPACES: u32 = u32::MAX;

/// Shows the window on every workspace, or only on the current one. Without this the other side could hide
/// the button that ends the session by switching to another workspace.
pub fn show_on_every_workspace(window: u32, is_everywhere: bool) -> Option<()> {
    let (c, number) = RustConnection::connect(None).ok()?;
    let root = c.setup().roots[number].root;
    let atom = |name: &[u8]| Some(c.intern_atom(false, name).ok()?.reply().ok()?.atom);
    let workspace = if is_everywhere {
        ALL_WORKSPACES
    } else {
        let found = c.get_property(false, root, atom(b"_NET_CURRENT_DESKTOP")?, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
        let current = found.value32()?.next()?;
        current
    };
    const FROM_A_PROGRAM: u32 = 1;
    let event = ClientMessageEvent::new(32, window, atom(b"_NET_WM_DESKTOP")?, [workspace, FROM_A_PROGRAM, 0, 0, 0]);
    let sent = c.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event).ok()?;
    sent.check().ok()
}

fn overlap(a: Area, b: Area) -> Option<Area> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let right = (a.x + a.width as i32).min(b.x + b.width as i32);
    let bottom = (a.y + a.height as i32).min(b.y + b.height as i32);
    (right > x && bottom > y).then(|| Area { x, y, width: (right - x) as u32, height: (bottom - y) as u32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_two_areas_share() {
        let screen = Area { x: 1920, y: 0, width: 1280, height: 1024 };
        let work = Area { x: 0, y: 30, width: 3200, height: 1000 };
        assert_eq!(overlap(screen, work), Some(Area { x: 1920, y: 30, width: 1280, height: 994 }));
        assert_eq!(overlap(screen, Area { x: 0, y: 0, width: 100, height: 100 }), None);
    }

    #[test]
    fn a_screen_that_is_gone_makes_room_for_the_first() {
        let at = |id, x, is_main| Monitor { id, name: String::new(), area: Area { x, y: 0, width: 800, height: 600 }, is_main };
        let all = [at(7, 0, false), at(9, 800, true)];
        assert_eq!([7, 9, 0, 5].map(|wanted| pick(&all, wanted).unwrap().id), [7, 9, 9, 9]);
        assert!(pick(&[], 7).is_none());
    }

    #[test]
    fn the_mouse_goes_to_the_chosen_screen() {
        let second = Monitor { id: 9, name: String::new(), area: Area { x: 800, y: 0, width: 800, height: 600 }, is_main: false };
        let target = Target::default();
        target.choose(&second);
        assert_eq!((target.wanted(), target.place()), (9, None), "nothing is shown yet");
        target.set_place(Some(Area { x: 0, ..second.area }));
        target.choose(&second);
        assert_eq!(target.place(), Some(second.area));
    }
}
