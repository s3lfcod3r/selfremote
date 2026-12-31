//! Key codes of the protocol (those of macOS) as Linux key codes. Table from OpenUU (MIT), see LICENSE.

pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 2;
pub const ALT: u32 = 4;
pub const META: u32 = 8;

pub const LEFT_CTRL: u16 = 29;
pub const LEFT_SHIFT: u16 = 42;
pub const LEFT_ALT: u16 = 56;
pub const LEFT_META: u16 = 125;

/// (Linux, protocol)
#[rustfmt::skip]
const PAIRS: &[(u16, u32)] = &[
    (1, 53), (59, 122), (60, 120), (61, 99), (62, 118), (63, 96), (64, 97), (65, 98), (66, 100), (67, 101), (68, 109),
    (87, 103), (88, 111), (183, 105), (184, 107), (185, 113), (186, 106), (187, 64), (188, 79), (189, 80),
    (41, 50), (2, 18), (3, 19), (4, 20), (5, 21), (6, 23), (7, 22), (8, 26), (9, 28), (10, 25), (11, 29), (12, 27), (13, 24), (14, 51),
    (15, 48), (16, 12), (17, 13), (18, 14), (19, 15), (20, 17), (21, 16), (22, 32), (23, 34), (24, 31), (25, 35), (26, 33), (27, 30), (43, 42),
    (58, 57), (30, 0), (31, 1), (32, 2), (33, 3), (34, 5), (35, 4), (36, 38), (37, 40), (38, 37), (39, 41), (40, 39), (28, 36),
    (42, 56), (44, 6), (45, 7), (46, 8), (47, 9), (48, 11), (49, 45), (50, 46), (51, 43), (52, 47), (53, 44), (54, 60), (86, 10),
    (29, 59), (125, 55), (56, 58), (57, 49), (100, 61), (126, 54), (97, 62),
    (110, 114), (111, 117), (102, 115), (107, 119), (104, 116), (109, 121), (105, 123), (106, 124), (108, 125), (103, 126),
    (69, 71), (98, 75), (55, 67), (74, 78), (78, 69), (96, 76), (83, 65), (117, 81),
    (82, 82), (79, 83), (80, 84), (81, 85), (75, 86), (76, 87), (77, 88), (71, 89), (72, 91), (73, 92),
];

/// Letters, digits and signs: the client means what is written on the key, not its place.
#[rustfmt::skip]
const SIGNS: &[(u32, char)] = &[
    (0, 'a'), (1, 's'), (2, 'd'), (3, 'f'), (4, 'h'), (5, 'g'), (6, 'z'), (7, 'x'), (8, 'c'), (9, 'v'), (11, 'b'), (12, 'q'),
    (13, 'w'), (14, 'e'), (15, 'r'), (16, 'y'), (17, 't'), (31, 'o'), (32, 'u'), (34, 'i'), (35, 'p'), (37, 'l'), (38, 'j'),
    (40, 'k'), (45, 'n'), (46, 'm'), (27, '-'), (43, ','), (47, '.'),
];

pub fn linux_code(code: u32) -> Option<u16> {
    PAIRS.iter().find(|p| p.1 == code).map(|p| p.0)
}

pub fn sign(code: u32) -> Option<char> {
    SIGNS.iter().find(|s| s.0 == code).map(|s| s.1)
}

/// The held keys a message mentions.
pub fn modifier_codes(bits: u32) -> impl Iterator<Item = u16> {
    [(CTRL, LEFT_CTRL), (SHIFT, LEFT_SHIFT), (ALT, LEFT_ALT), (META, LEFT_META)]
        .into_iter().filter(move |m| bits & m.0 != 0).map(|m| m.1)
}

pub fn is_modifier(linux: u16) -> bool {
    matches!(linux, 29 | 42 | 54 | 56 | 97 | 100 | 125 | 126)
}

/// The name X and Wayland have for a character.
pub fn keysym(c: char) -> u32 {
    match c {
        '\n' | '\r' => 0xFF0D,
        '\t' => 0xFF09,
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as u32,
        '€' => 0x20AC,
        _ => 0x0100_0000 | c as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_of_the_browser_exists() {
        let keys = [18, 19, 20, 21, 22, 23, 25, 26, 28, 29, 36, 48, 49, 51, 53, 57, 76, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92, 65, 67, 69,
            75, 78, 122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 114, 115, 116, 117, 119, 121, 123, 124, 125, 126, 55, 24, 27, 43, 47, 44];
        assert!(keys.iter().all(|k| linux_code(*k).is_some()));
        assert_eq!(linux_code(114), Some(110));
        assert_eq!(modifier_codes(CTRL | ALT).collect::<Vec<_>>(), [29, 56]);
    }

    #[test]
    fn characters_have_names() {
        assert_eq!((keysym('ä'), keysym('€'), keysym('ж')), (0xE4, 0x20AC, 0x0100_0436));
    }
}
