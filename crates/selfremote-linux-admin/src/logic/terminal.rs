//! Text screen of a remote command line, the same as in the other admin programs: reads the VT output and keeps the
//! visible cells and the lines that were scrolled away.
use std::collections::VecDeque;

pub const BOLD: u8 = 1;
pub const FAINT: u8 = 2;
pub const ITALIC: u8 = 4;
pub const UNDERLINE: u8 = 8;
pub const INVERSE: u8 = 16;
/// Right half of a character that is two cells wide.
pub const TAIL: u8 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Colour { Usual, Palette(u8), Rgb(u8, u8, u8) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell { pub sign: char, pub fore: Colour, pub back: Colour, pub style: u8 }

impl Cell {
    pub const BLANK: Self = Self { sign: ' ', fore: Colour::Usual, back: Colour::Usual, style: 0 };
}

const MOST_HISTORY: usize = 5000;
const MOST_SEQUENCE: usize = 4096;
/// A window never asks for more; keeps the memory small whatever happens.
const MOST_SIDE: usize = 1000;

#[derive(Clone, Copy, PartialEq)]
enum State { Text, Escape, EscapeSkip, Command, Title, TitleEscape }

pub(super) type Line = Vec<Cell>;

pub struct Screen {
    pub(super) cols: usize,
    pub(super) rows: usize,
    /// Column and row.
    pub(super) cursor: (usize, usize),
    pub is_cursor_visible: bool,
    pub uses_application_cursor: bool,
    pub brackets_paste: bool,
    /// Answers the program on the other side asked for: place of the pointer, kind of terminal.
    pub(super) replies: Vec<String>,
    pub(super) history: VecDeque<Line>,
    pub(super) lines: Vec<Line>,
    /// Set aside while a program fills the window.
    pub(super) main: Option<Vec<Line>>,
    state: State,
    pub(super) sequence: String,
    pub(super) pen: Cell,
    /// First and last line that scroll.
    pub(super) region: (usize, usize),
    pub(super) is_wrap_pending: bool,
    pub(super) wraps: bool,
    pub(super) saved: ((usize, usize), Cell),
    pending: Vec<u8>,
}

impl Screen {
    pub fn new(cols: usize, rows: usize) -> Self {
        let (cols, rows) = (cols.clamp(2, MOST_SIDE), rows.clamp(2, MOST_SIDE));
        Self {
            cols, rows, cursor: (0, 0), is_cursor_visible: true, uses_application_cursor: false, brackets_paste: false, replies: Vec::new(),
            history: VecDeque::new(), lines: vec![vec![Cell::BLANK; cols]; rows], main: None, state: State::Text, sequence: String::new(), pen: Cell::BLANK,
            region: (0, rows - 1), is_wrap_pending: false, wraps: true, saved: ((0, 0), Cell::BLANK), pending: Vec::new(),
        }
    }

    pub fn size(&self) -> (usize, usize) { (self.cols, self.rows) }
    pub fn cursor(&self) -> (usize, usize) { self.cursor }
    pub fn history_count(&self) -> usize { self.history.len() }
    pub fn total_lines(&self) -> usize { self.history.len() + self.rows }
    pub fn take_replies(&mut self) -> Vec<String> { std::mem::take(&mut self.replies) }

    pub fn line(&self, index: usize) -> &[Cell] {
        let line = self.history.get(index).or_else(|| self.lines.get(index.checked_sub(self.history.len())?));
        line.map_or(&[], Vec::as_slice)
    }

    pub fn text(&self, index: usize, from: usize, to: usize) -> String {
        let line = self.line(index);
        let last = to.min(line.len());
        let text: String = line[from.min(last)..last].iter().filter(|c| c.style & TAIL == 0).map(|c| c.sign).collect();
        text.trim_end_matches(' ').into()
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let (cols, rows) = (cols.clamp(2, MOST_SIDE), rows.clamp(2, MOST_SIDE));
        if (cols, rows) == (self.cols, self.rows) {
            return;
        }
        let overflow = self.cursor.1.saturating_sub(rows - 1);
        if self.main.is_none() {
            for line in self.lines[..overflow].to_vec() { self.keep(line); }
        }
        self.lines = fit(&self.lines[overflow..], cols, rows);
        self.main = self.main.take().map(|main| fit(&main, cols, rows));
        (self.cols, self.rows, self.region, self.is_wrap_pending) = (cols, rows, (0, rows - 1), false);
        self.cursor = (self.cursor.0.min(cols - 1), (self.cursor.1 - overflow).min(rows - 1));
    }

    pub fn feed(&mut self, data: &[u8]) {
        let mut bytes = std::mem::take(&mut self.pending);
        bytes.extend_from_slice(data);
        // A character that is cut in two waits for its rest.
        self.pending = bytes.split_off(bytes.len() - unfinished(&bytes));
        for sign in String::from_utf8_lossy(&bytes).chars() { self.step(sign); }
    }

    pub(super) fn keep(&mut self, line: Line) {
        if self.history.len() >= MOST_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(line);
    }

    fn step(&mut self, sign: char) {
        match self.state {
            State::Text => match sign {
                '\x1B' => self.state = State::Escape,
                '\0'..='\x1F' => self.control(sign),
                '\x7F' => {}
                _ => self.put(sign),
            },
            State::Escape => self.step_escape(sign),
            State::EscapeSkip => self.state = State::Text,
            State::Command => self.step_command(sign),
            // Nobody needs the title of the other side; it is only skipped.
            State::Title => match sign { '\x07' => self.state = State::Text, '\x1B' => self.state = State::TitleEscape, _ => {} },
            State::TitleEscape => {
                self.state = State::Text;
                if sign != '\\' { self.step(sign); }
            }
        }
    }

    fn control(&mut self, sign: char) {
        match sign {
            '\r' => self.move_to(0, self.cursor.1),
            '\n' | '\x0B' | '\x0C' => self.line_feed(),
            '\x08' => self.move_to(self.cursor.0.saturating_sub(1), self.cursor.1),
            '\t' => self.cursor.0 = ((self.cursor.0 / 8 + 1) * 8).min(self.cols - 1),
            _ => {}
        }
    }

    fn put(&mut self, sign: char) {
        let width = width(sign);
        if width == 0 {
            return;
        }
        if self.is_wrap_pending || self.cursor.0 + width > self.cols {
            if self.wraps {
                self.cursor.0 = 0;
                self.line_feed();
            } else {
                self.cursor.0 = self.cols - width;
            }
            self.is_wrap_pending = false;
        }
        let (x, y) = self.cursor;
        self.lines[y][x] = Cell { sign, ..self.pen };
        if width == 2 {
            self.lines[y][x + 1] = Cell { sign: ' ', style: self.pen.style | TAIL, ..self.pen };
        }
        self.cursor.0 += width;
        if self.cursor.0 >= self.cols {
            self.cursor.0 = self.cols - 1;
            self.is_wrap_pending = true;
        }
    }

    pub(super) fn line_feed(&mut self) {
        self.is_wrap_pending = false;
        if self.cursor.1 == self.region.1 { self.scroll_up(1) } else if self.cursor.1 < self.rows - 1 { self.cursor.1 += 1 }
    }

    pub(super) fn fill(&self) -> Cell { Cell { back: self.pen.back, ..Cell::BLANK } }

    pub(super) fn scroll_up(&mut self, count: usize) {
        self.shift_up(self.region.0, count, self.region.0 == 0 && self.main.is_none());
    }

    pub(super) fn shift_up(&mut self, from: usize, count: usize, keeps_history: bool) {
        for _ in 0..count.min(self.region.1 + 1 - from) {
            let gone = self.lines.remove(from);
            if keeps_history { self.keep(gone); }
            self.lines.insert(self.region.1, vec![self.fill(); self.cols]);
        }
    }

    pub(super) fn shift_down(&mut self, from: usize, count: usize) {
        for _ in 0..count.min(self.region.1 + 1 - from) {
            self.lines.remove(self.region.1);
            self.lines.insert(from, vec![self.fill(); self.cols]);
        }
    }

    fn step_escape(&mut self, sign: char) {
        self.state = State::Text;
        match sign {
            '[' => {
                self.sequence.clear();
                self.state = State::Command;
            }
            ']' | 'P' | '_' | '^' | 'X' => self.state = State::Title,
            '(' | ')' | '*' | '+' | '#' | '%' => self.state = State::EscapeSkip,
            '7' => self.saved = (self.cursor, self.pen),
            '8' => self.restore_cursor(),
            'D' => self.line_feed(),
            'E' => {
                self.cursor.0 = 0;
                self.line_feed();
            }
            'M' if self.cursor.1 == self.region.0 => self.shift_down(self.region.0, 1),
            'M' => self.move_to(self.cursor.0, self.cursor.1.saturating_sub(1)),
            'c' => *self = Self { history: std::mem::take(&mut self.history), replies: std::mem::take(&mut self.replies), ..Self::new(self.cols, self.rows) },
            _ => {}
        }
    }

    fn step_command(&mut self, sign: char) {
        match sign {
            '\x1B' => self.state = State::Escape,
            '\0'..='\x1F' => self.control(sign),
            '@'..='~' => {
                self.state = State::Text;
                self.finish_command(sign);
            }
            _ => if self.sequence.len() < MOST_SEQUENCE { self.sequence.push(sign) },
        }
    }

    pub(super) fn move_to(&mut self, x: usize, y: usize) {
        self.cursor = (x.min(self.cols - 1), y.min(self.rows - 1));
        self.is_wrap_pending = false;
    }

    pub(super) fn restore_cursor(&mut self) {
        let ((x, y), pen) = self.saved;
        self.move_to(x, y);
        self.pen = pen;
    }
}

fn fit(old: &[Line], cols: usize, rows: usize) -> Vec<Line> {
    (0..rows).map(|row| {
        let mut line: Line = old.get(row).map(|l| l.iter().take(cols).copied().collect()).unwrap_or_default();
        line.resize(cols, Cell::BLANK);
        line
    }).collect()
}

fn unfinished(bytes: &[u8]) -> usize {
    for (back, byte) in bytes.iter().rev().take(3).enumerate() {
        let length = match byte { 0x80..=0xBF => continue, 0xF0.. => 4, 0xE0.. => 3, 0xC0.. => 2, _ => 1 };
        return if length > back + 1 { back + 1 } else { 0 };
    }
    0
}

fn width(sign: char) -> usize {
    match sign as u32 {
        0x300..=0x36F | 0x200B..=0x200D | 0x20E3 | 0xFE00..=0xFE0F => 0,
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

/// RGB of a palette number. `basic` holds the first sixteen.
pub fn rgb(number: u8, basic: &[[u8; 3]; 16]) -> [u8; 3] {
    let level = |step: u8| if step == 0 { 0 } else { 55 + step * 40 };
    match number {
        0..=15 => basic[number as usize],
        16..=231 => [level((number - 16) / 36), level((number - 16) / 6 % 6), level((number - 16) % 6)],
        232.. => [8 + (number - 232) * 10; 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(text: &str, cols: usize, rows: usize) -> Screen {
        let mut screen = Screen::new(cols, rows);
        screen.feed(text.as_bytes());
        screen
    }

    fn lines(text: &str, cols: usize) -> Vec<String> {
        let screen = screen(text, cols, 4);
        (0..screen.total_lines()).map(|l| screen.text(l, 0, usize::MAX)).collect()
    }

    #[test]
    fn writes() {
        assert_eq!(lines("one\r\ntwo", 20), ["one", "two", "", ""]);
        assert_eq!(lines("abc\x08X", 20)[0], "abX");
        assert_eq!(lines("0123456789", 5), ["01234", "56789", "", ""]);
        assert_eq!(screen("1\r\n2\r\n3\r\n4\r\n5", 20, 4).history_count(), 1);
    }

    #[test]
    fn follows_commands() {
        assert_eq!(lines("hello\x1B[2J\x1B[Hx", 20)[0], "x");
        assert_eq!(lines("hello\r\x1B[Kx", 20)[0], "x");
        assert_eq!(lines("\x1B[2;3HX", 20)[1], "  X");
        assert_eq!(lines("\x1B]0;a title\x07x", 20)[0], "x");
        assert_eq!(lines("main\x1B[?1049hother\x1B[?1049l", 20)[0], "main");
        assert_eq!(lines("abcd\x1B[1;2H\x1B[2Px\x1B[1;1H\x1B[@y", 20)[0], "yax");
        let coloured = screen("\x1B[31mr\x1B[0mn\x1B[38;2;1;2;3mt\x1B[38:5:200mp", 20, 4);
        let colours: Vec<_> = coloured.line(0)[..4].iter().map(|c| c.fore).collect();
        assert_eq!(colours, [Colour::Palette(1), Colour::Usual, Colour::Rgb(1, 2, 3), Colour::Palette(200)]);
        let mut asked = screen("ab\x1B[6n", 20, 4);
        assert_eq!(asked.take_replies(), ["\x1B[1;3R"]);
        assert!(asked.take_replies().is_empty());
    }

    #[test]
    fn letters_may_arrive_in_pieces() {
        let mut screen = Screen::new(10, 2);
        for byte in "Grüße €".bytes() { screen.feed(&[byte]); }
        assert_eq!(screen.text(0, 0, 10), "Grüße €");
    }

    /// What comes from the other computer must never stop the program.
    #[test]
    fn survives_nonsense() {
        let mut seed = 42u64;
        let mut dice = |most: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % most
        };
        let signs: Vec<char> = "\x1B[]?;0123456789ABCDHJKLMPSTXmhlrsu@\r\n\t \x07\x08äあ".chars().collect();
        for _ in 0..2000 {
            let text: String = (0..400).map(|_| signs[dice(signs.len())]).collect();
            let mut screen = screen(&text, 12, 5);
            screen.resize(1 + dice(30), 1 + dice(10));
            let noise: Vec<u8> = (0..200).map(|_| dice(256) as u8).collect();
            screen.feed(&noise);
            screen.feed(text.as_bytes());
            assert!(screen.cursor.0 < screen.cols && screen.cursor.1 < screen.rows);
            assert!(screen.lines.len() == screen.rows && screen.lines.iter().all(|l| l.len() == screen.cols));
        }
    }

    #[test]
    fn palette() {
        let basic = [[7; 3]; 16];
        assert_eq!((rgb(3, &basic), rgb(16, &basic), rgb(231, &basic), rgb(255, &basic)), ([7; 3], [0; 3], [255; 3], [238; 3]));
    }
}
