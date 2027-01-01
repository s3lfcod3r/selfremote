//! What a key means to a command line.
use super::keyplan::{key, ALT, CONTROL, SHIFT};

/// None for keys that write something. `letter` is what the key writes without modifiers.
pub fn sequence(special: Option<u32>, letter: &str, held: u32, uses_application_cursor: bool) -> Option<String> {
    let modifier = 1 + u32::from(held & SHIFT != 0) + 2 * u32::from(held & ALT != 0) + 4 * u32::from(held & CONTROL != 0);
    let edge = |sign: char, plain: char| if modifier > 1 { format!("\x1B[1;{modifier}{sign}") } else { format!("\x1B{plain}{sign}") };
    let coded = |code: u32| if modifier > 1 { format!("\x1B[{code};{modifier}~") } else { format!("\x1B[{code}~") };
    let arrow = if uses_application_cursor { 'O' } else { '[' };
    let Some(code) = special else { return control_letter(letter, held) };
    Some(match code {
        key::RETURN => "\r".into(),
        key::BACKSPACE => if held & CONTROL != 0 { "\x08" } else { "\x7F" }.into(),
        key::TAB => if held & SHIFT != 0 { "\x1B[Z" } else { "\t" }.into(),
        key::ESCAPE => "\x1B".into(),
        key::UP => edge('A', arrow),
        key::DOWN => edge('B', arrow),
        key::RIGHT => edge('C', arrow),
        key::LEFT => edge('D', arrow),
        key::HOME => edge('H', '['),
        key::END => edge('F', '['),
        key::INSERT => coded(2),
        key::DELETE => coded(3),
        key::PAGE_UP => coded(5),
        key::PAGE_DOWN => coded(6),
        key::SPACE => return control_letter(" ", held),
        _ => match key::FUNCTIONS.iter().position(|f| *f == code)? {
            at @ 0..=3 => edge(char::from(b'P' + at as u8), 'O'),
            at => coded([15, 17, 18, 19, 20, 21, 23, 24][at - 4]),
        },
    })
}

/// By the letter, so that Control and Z work on a German keyboard too.
fn control_letter(letter: &str, held: u32) -> Option<String> {
    let sign = letter.chars().next().filter(|_| held & CONTROL != 0)?.to_ascii_lowercase();
    match sign {
        ' ' => Some("\0".into()),
        'a'..='z' => Some(char::from(sign as u8 - b'a' + 1).into()),
        _ => None,
    }
}

/// Without the escape sign a pasted text cannot end the paste mode early and run commands.
pub fn paste(text: &str, is_bracketed: bool) -> String {
    let plain = text.replace("\r\n", "\r").replace('\n', "\r").replace('\x1B', "");
    if is_bracketed { format!("\x1B[200~{plain}\x1B[201~") } else { plain }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        let plain = |code| sequence(Some(code), "", 0, false).unwrap();
        assert_eq!((plain(key::RETURN).as_str(), plain(key::UP).as_str(), plain(key::FUNCTIONS[0]).as_str(), plain(key::FUNCTIONS[4]).as_str()), ("\r", "\x1B[A", "\x1BOP", "\x1B[15~"));
        assert_eq!(sequence(Some(key::UP), "", 0, true).unwrap(), "\x1BOA");
        assert_eq!(sequence(Some(key::RIGHT), "", CONTROL, false).unwrap(), "\x1B[1;5C");
        assert_eq!(sequence(Some(key::DELETE), "", SHIFT, false).unwrap(), "\x1B[3;2~");
        assert_eq!(sequence(None, "c", CONTROL, false).unwrap(), "\x03");
        assert_eq!((sequence(None, "a", 0, false), sequence(None, "ä", CONTROL, false)), (None, None));
    }

    #[test]
    fn a_pasted_text_stays_a_text() {
        assert_eq!(paste("a\r\nb\x1B[201~", true), "\x1B[200~a\rb[201~\x1B[201~");
    }
}
