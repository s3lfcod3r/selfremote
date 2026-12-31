//! Mouse and keyboard through XTest. Decided by the kind of session, never by DISPLAY: under Wayland
//! that points to Xwayland, where such input reaches old programs only.
use std::sync::{Arc, Mutex};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, ModMask, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::keymap::{Keymap, ALTGR, SHIFT};
use super::Area;
use crate::input::{Action, Injector, Press};
use crate::keys;
use crate::stream::lock;

const KEY_OFFSET: u16 = 8;
const SHIFT_KEY: u8 = 50;
const USE_CORE_KEYBOARD: u16 = 0x100;
/// Programs need a moment to notice a changed key.
const REMAP_PAUSE: Duration = Duration::from_millis(12);

pub struct X11Input {
    c: RustConnection,
    root: u32,
    place: Arc<Mutex<Option<Area>>>,
    map: Keymap,
    layout: usize,
    held_keys: Vec<u8>,
    held_buttons: Vec<u8>,
}

impl X11Input {
    pub fn open(place: Arc<Mutex<Option<Area>>>) -> Option<Self> {
        let (c, number) = RustConnection::connect(None).ok()?;
        c.xtest_get_version(2, 2).ok()?.reply().ok()?;
        let _ = c.xkb_use_extension(1, 0).ok().and_then(|r| r.reply().ok());
        let root = c.setup().roots[number].root;
        let map = Keymap::read(&c, 0)?;
        Some(Self { c, root, place, map, layout: 0, held_keys: Vec::new(), held_buttons: Vec::new() })
    }

    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) {
        let _ = self.c.xtest_fake_input(kind, detail, x11rb::CURRENT_TIME, self.root, x, y, 0);
    }

    fn key(&mut self, code: u8, is_down: bool) {
        self.held_keys.retain(|k| *k != code);
        if is_down {
            self.held_keys.push(code);
        }
        self.fake(if is_down { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT }, code, 0, 0);
    }

    fn tap(&self, code: u8) {
        self.fake(KEY_PRESS_EVENT, code, 0, 0);
        self.fake(KEY_RELEASE_EVENT, code, 0, 0);
    }

    fn move_to(&self, x: f32, y: f32) {
        let Some(area) = *lock(&self.place) else { return };
        let on = |at: f32, start: i32, size: u32| (start + (at.round() as i32).clamp(0, size as i32 - 1)) as i16;
        self.fake(MOTION_NOTIFY_EVENT, 0, on(x, area.x, area.width), on(y, area.y, area.height));
    }

    /// Reads the layout again when the person switched it. Returns whether Caps Lock is on.
    fn refresh(&mut self) -> bool {
        let mut is_stale = false;
        while let Ok(Some(event)) = self.c.poll_for_event() {
            is_stale |= matches!(event, Event::MappingNotify(_));
        }
        let state = self.c.xkb_get_state(USE_CORE_KEYBOARD).ok().and_then(|r| r.reply().ok());
        let layout = state.as_ref().map_or(0, |s| usize::from(u8::from(s.group)));
        if is_stale || layout != self.layout {
            if let Some(map) = Keymap::read(&self.c, layout) {
                (self.map, self.layout) = (map, layout);
            }
        }
        state.is_some_and(|s: xkb::GetStateReply| s.locked_mods.contains(ModMask::LOCK))
    }

    fn write(&mut self, text: &str) {
        let has_caps = self.refresh();
        let mut is_remapped = false;
        for c in text.chars().filter(|c| *c != '\r') {
            let sym = keys::keysym(c);
            match self.map.find(sym) {
                Some((code, held)) => self.write_key(code, if has_caps && c.is_alphabetic() { held ^ SHIFT } else { held }),
                None => is_remapped |= self.write_remapped(sym),
            }
        }
        if let (true, Some(spare)) = (is_remapped, self.map.spare) {
            let _ = self.c.change_keyboard_mapping(1, spare, 1, &[0]);
            let _ = self.c.sync();
        }
    }

    fn write_key(&self, code: u8, held: u8) {
        let with = [(SHIFT, SHIFT_KEY), (ALTGR, self.map.altgr)];
        with.iter().filter(|m| held & m.0 != 0).for_each(|m| self.fake(KEY_PRESS_EVENT, m.1, 0, 0));
        self.tap(code);
        with.iter().rev().filter(|m| held & m.0 != 0).for_each(|m| self.fake(KEY_RELEASE_EVENT, m.1, 0, 0));
    }

    fn write_remapped(&self, sym: u32) -> bool {
        let Some(spare) = self.map.spare else { return false };
        if self.c.change_keyboard_mapping(1, spare, 2, &[sym, sym]).is_err() {
            return false;
        }
        let _ = self.c.sync();
        std::thread::sleep(REMAP_PAUSE);
        self.tap(spare);
        let _ = self.c.sync();
        std::thread::sleep(REMAP_PAUSE);
        true
    }

    fn press(&mut self, press: &Press) {
        let by_sign = keys::sign(press.code).filter(|_| press.modifiers != 0).and_then(|sign| {
            if press.is_down {
                self.refresh();
            }
            self.map.find(keys::keysym(sign)).filter(|k| k.1 == 0).map(|k| k.0)
        });
        let Some(code) = by_sign.or_else(|| keys::linux_code(press.code).and_then(|k| u8::try_from(k + KEY_OFFSET).ok())) else { return };
        let is_modifier = keys::linux_code(press.code).is_some_and(keys::is_modifier);
        let with: Vec<u8> = keys::modifier_codes(if is_modifier { 0 } else { press.modifiers }).map(|k| (k + KEY_OFFSET) as u8).collect();
        if press.is_down {
            if press.is_repeat {
                self.key(code, false);
            }
            with.iter().for_each(|k| if !self.held_keys.contains(k) { self.key(*k, true) });
            self.key(code, true);
        } else {
            self.key(code, false);
            with.iter().rev().for_each(|k| self.key(*k, false));
        }
    }
}

impl Injector for X11Input {
    fn inject(&mut self, action: Action) {
        match action {
            Action::Move { x, y } => self.move_to(x, y),
            Action::Button { button, is_down } => {
                let button = [1, 3, 2][button.min(2) as usize];
                self.held_buttons.retain(|b| *b != button);
                if is_down {
                    self.held_buttons.push(button);
                }
                self.fake(if is_down { BUTTON_PRESS_EVENT } else { BUTTON_RELEASE_EVENT }, button, 0, 0);
            }
            Action::Wheel { right, up, .. } => {
                for (steps, more, less) in [(up, 4, 5), (right, 7, 6)] {
                    for _ in 0..steps.abs() {
                        let button = if steps > 0 { more } else { less };
                        self.fake(BUTTON_PRESS_EVENT, button, 0, 0);
                        self.fake(BUTTON_RELEASE_EVENT, button, 0, 0);
                    }
                }
            }
            Action::Key(press) => self.press(&press),
            Action::Text(text) => self.write(&text),
        }
        let _ = self.c.flush();
    }

    fn release_all(&mut self) {
        for key in std::mem::take(&mut self.held_keys).into_iter().rev() {
            self.fake(KEY_RELEASE_EVENT, key, 0, 0);
        }
        for button in std::mem::take(&mut self.held_buttons) {
            self.fake(BUTTON_RELEASE_EVENT, button, 0, 0);
        }
        let _ = self.c.flush();
    }
}
