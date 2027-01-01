//! The classic display server. Parts of the input follow the Linux host of OpenUU (MIT), see LICENSE.
mod input;
mod keymap;
mod memory;
mod pointer;
mod screen;

pub use input::X11Input;
pub use pointer::PointerWatch;
pub use screen::X11Screen;

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask};
use x11rb::rust_connection::RustConnection;

/// A part of the desktop in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }

/// The first screen, or everything when there is no information about screens.
pub fn main_screen(c: &RustConnection, root: u32) -> Option<Area> {
    let whole = c.get_geometry(root).ok()?.reply().ok()?;
    let whole = Area { x: 0, y: 0, width: whole.width.into(), height: whole.height.into() };
    let monitors = c.randr_get_monitors(root, true).ok().and_then(|m| m.reply().ok()).map(|m| m.monitors).unwrap_or_default();
    let area = monitors.iter().find(|m| m.primary).or(monitors.first())
        .map(|m| Area { x: m.x.into(), y: m.y.into(), width: m.width.into(), height: m.height.into() })
        .and_then(|m| overlap(m, whole)).unwrap_or(whole);
    // The encoder needs even numbers.
    Some(Area { width: area.width & !1, height: area.height & !1, ..area }).filter(|a| a.width >= 64 && a.height >= 64)
}

/// The first screen without panels, for placing the own window.
pub fn work_area() -> Option<Area> {
    let (c, number) = RustConnection::connect(None).ok()?;
    let root = c.setup().roots[number].root;
    let screen = main_screen(&c, root)?;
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
}
