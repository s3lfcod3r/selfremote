//! Letters travel as text, so both keyboards may have different layouts. Shortcuts and special keys travel as key codes
//! of macOS; every help program translates them.
use super::event::System;

// Bits of the protocol.
pub const SHIFT: u32 = 1;
pub const CONTROL: u32 = 2;
pub const ALT: u32 = 4;
/// The Windows key, Command on a Mac.
pub const META: u32 = 8;

pub mod key {
    pub const V: u32 = 9;
    pub const RETURN: u32 = 36;
    pub const TAB: u32 = 48;
    pub const SPACE: u32 = 49;
    pub const BACKSPACE: u32 = 51;
    pub const ESCAPE: u32 = 53;
    pub const SYSTEM: u32 = 55;
    pub const INSERT: u32 = 114;
    pub const HOME: u32 = 115;
    pub const PAGE_UP: u32 = 116;
    pub const DELETE: u32 = 117;
    pub const END: u32 = 119;
    pub const PAGE_DOWN: u32 = 121;
    pub const LEFT: u32 = 123;
    pub const RIGHT: u32 = 124;
    pub const DOWN: u32 = 125;
    pub const UP: u32 = 126;
    /// F1 to F12
    pub const FUNCTIONS: [u32; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke { pub key: u32, pub held: u32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// What the keyboard writes goes out as text.
    Text,
    Stroke(Stroke),
    /// The same, but the clipboard goes first.
    Paste(Stroke),
}

// By the letter and not by the place: on a German keyboard Z and Y are swapped.
#[rustfmt::skip]
const LETTERS: &[(char, u32)] = &[
    ('a', 0), ('s', 1), ('d', 2), ('f', 3), ('h', 4), ('g', 5), ('z', 6), ('x', 7), ('c', 8), ('v', 9), ('b', 11), ('q', 12), ('w', 13),
    ('e', 14), ('r', 15), ('y', 16), ('t', 17), ('o', 31), ('u', 32), ('i', 34), ('p', 35), ('l', 37), ('j', 38), ('k', 40), ('n', 45), ('m', 46),
    ('+', 24), ('=', 24), ('-', 27), (',', 43), ('.', 47), ('/', 44), (' ', 49),
    ('1', 18), ('2', 19), ('3', 20), ('4', 21), ('6', 22), ('5', 23), ('9', 25), ('7', 26), ('8', 28), ('0', 29),
];

/// `special`: a key that writes nothing. `letter`: what the key writes without modifiers.
pub fn action(special: Option<u32>, letter: &str, held: u32, system: System) -> Action {
    let sign = || letter.to_lowercase().chars().next().and_then(|c| LETTERS.iter().find(|l| l.0 == c)).map(|l| l.1);
    let is_shortcut = held & (CONTROL | ALT | META) != 0;
    let code = match special {
        Some(code) => code,
        None if is_shortcut => match sign() { Some(code) => code, None => return Action::Text },
        None => return Action::Text,
    };
    // Hands that know a PC: Control does what Command does on a Mac.
    let is_swapped = system == System::Mac && held & CONTROL != 0;
    let stroke = Stroke { key: code, held: if is_swapped { held & !CONTROL | META } else { held } };
    let is_paste = (code == key::V && held & CONTROL != 0 && held & ALT == 0) || (code == key::INSERT && held == SHIFT);
    if is_paste { Action::Paste(stroke) } else { Action::Stroke(stroke) }
}

/// Keys that this computer keeps for itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Special { System, CloseTab, SwitchWindow, CloseWindow, Tasks, Secure }

impl Special {
    pub fn all_for(system: System) -> &'static [Self] {
        const ALL: [Special; 6] = [Special::System, Special::CloseTab, Special::SwitchWindow, Special::CloseWindow, Special::Tasks, Special::Secure];
        match system { System::Windows => &ALL, System::Linux => &ALL[..4], System::Mac | System::Android => &[] }
    }

    pub fn stroke(self) -> Stroke {
        let (key, held) = match self {
            Self::System => (key::SYSTEM, 0),
            Self::CloseTab => (13, CONTROL),
            Self::SwitchWindow => (key::TAB, ALT),
            Self::CloseWindow => (key::FUNCTIONS[3], ALT),
            Self::Tasks => (key::ESCAPE, CONTROL | SHIFT),
            Self::Secure => (key::DELETE, CONTROL | ALT),
        };
        Stroke { key, held }
    }
}

const LINES_PER_STEP: f32 = 3.0;
/// The help program for Windows multiplies pixels by 3.5.
const WINDOWS_PIXELS: f32 = 1.0 / 3.5;

/// How far something is scrolled, in the measure of the other side.
pub fn scroll(x: f32, y: f32, is_precise: bool, system: System) -> (f32, f32) {
    if !x.is_finite() || !y.is_finite() {
        return (0.0, 0.0);
    }
    if is_precise {
        let factor = if system == System::Android { 1.0 } else { WINDOWS_PIXELS };
        return (x * factor, y * factor);
    }
    let step = |value: f32| if value == 0.0 { 0.0 } else { value.signum() * value.abs().round().clamp(1.0, 5.0) * LINES_PER_STEP };
    (step(x), step(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(key: u32, held: u32) -> Action { Action::Stroke(Stroke { key, held }) }

    #[test]
    fn letters_are_text() {
        assert_eq!(action(None, "a", 0, System::Windows), Action::Text);
        assert_eq!(action(None, "ö", SHIFT, System::Windows), Action::Text);
        assert_eq!(action(None, "ö", CONTROL, System::Windows), Action::Text, "no key of the protocol");
    }

    #[test]
    fn shortcuts_go_by_the_letter() {
        assert_eq!(action(None, "c", CONTROL, System::Windows), stroke(8, CONTROL));
        assert_eq!(action(None, "C", CONTROL | SHIFT, System::Linux), stroke(8, CONTROL | SHIFT));
        assert_eq!(action(None, "z", CONTROL, System::Windows), stroke(6, CONTROL));
        assert_eq!(action(None, "f", ALT, System::Windows), stroke(3, ALT), "opens a menu");
        assert_eq!(action(None, "c", CONTROL, System::Mac), stroke(8, META));
        assert_eq!(action(None, "v", CONTROL, System::Windows), Action::Paste(Stroke { key: 9, held: CONTROL }));
        assert_eq!(action(Some(key::INSERT), "", SHIFT, System::Windows), Action::Paste(Stroke { key: key::INSERT, held: SHIFT }));
        assert_eq!(action(Some(key::LEFT), "", CONTROL, System::Windows), stroke(key::LEFT, CONTROL));
        assert_eq!(Special::CloseWindow.stroke(), Stroke { key: 118, held: ALT });
        assert!(Special::all_for(System::Mac).is_empty() && Special::all_for(System::Linux).len() == 4);
    }

    #[test]
    fn scrolling() {
        assert_eq!(scroll(0.0, 0.1, false, System::Windows).1, 3.0);
        assert_eq!(scroll(0.0, -40.0, false, System::Windows).1, -15.0);
        assert_eq!(scroll(7.0, 7.0, true, System::Android).0, 7.0);
        assert!((scroll(7.0, 7.0, true, System::Windows).0 - 2.0).abs() < 0.001);
        assert_eq!(scroll(f32::NAN, 1.0, true, System::Windows), (0.0, 0.0));
    }
}
