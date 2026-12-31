//! Which key writes which character in the layout the person uses.
use std::collections::HashMap;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

pub const SHIFT: u8 = 1;
pub const ALTGR: u8 = 2;
const ALTGR_SYM: u32 = 0xFE03;
const ALTGR_KEY: u8 = 108;
/// Where the levels of the first layout are: plain, Shift, AltGr, AltGr+Shift. The second one follows two places later.
const LEVELS: [(usize, u8); 4] = [(0, 0), (1, SHIFT), (4, ALTGR), (5, ALTGR | SHIFT)];

#[derive(Default)]
pub struct Keymap {
    keys: HashMap<u32, (u8, u8)>,
    pub altgr: u8,
    /// A key without any meaning, for characters the layout does not have.
    pub spare: Option<u8>,
}

impl Keymap {
    pub fn read(c: &RustConnection, layout: usize) -> Option<Self> {
        let (first, last) = (c.setup().min_keycode, c.setup().max_keycode);
        let reply = c.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        Some(Self::from_table(first, reply.keysyms_per_keycode.into(), &reply.keysyms, layout))
    }

    fn from_table(first: u8, per_key: usize, table: &[u32], layout: usize) -> Self {
        let mut map = Self { altgr: ALTGR_KEY, ..Self::default() };
        if per_key == 0 {
            return map;
        }
        let offset = if layout == 1 { 2 } else { 0 };
        for (level, (place, held)) in LEVELS.into_iter().enumerate() {
            for (i, key) in table.chunks_exact(per_key).enumerate() {
                let code = first + i as u8;
                match key.get(place + if level < 2 { offset } else { 0 }) {
                    Some(&ALTGR_SYM) if level == 0 => map.altgr = code,
                    Some(&sym) if sym != 0 => { map.keys.entry(sym).or_insert((code, held)); }
                    _ => {}
                }
            }
        }
        map.spare = table.chunks_exact(per_key).enumerate().rev().find(|(_, key)| key.iter().all(|s| *s == 0)).map(|(i, _)| first + i as u8);
        map
    }

    /// The key and what has to be held with it.
    pub fn find(&self, sym: u32) -> Option<(u8, u8)> {
        self.keys.get(&sym).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_signs_behind_altgr() {
        // German: q, z on the place of y, AltGr, and a key without meaning.
        let table = [
            [0x71, 0x51, 0x71, 0x51, 0x40, 0x7D9], [0x7A, 0x5A, 0x7A, 0x5A, 0, 0], [ALTGR_SYM, 0, ALTGR_SYM, 0, 0, 0], [0; 6],
        ].concat();
        let map = Keymap::from_table(24, 6, &table, 0);
        assert_eq!(map.find('@' as u32), Some((24, ALTGR)));
        assert_eq!(map.find('Z' as u32), Some((25, SHIFT)));
        assert_eq!((map.altgr, map.spare), (26, Some(27)));
    }
}
