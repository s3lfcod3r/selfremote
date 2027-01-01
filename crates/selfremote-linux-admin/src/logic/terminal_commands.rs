//! The commands between ESC [ and a letter.
use super::terminal::{Cell, Colour, Screen, BOLD, FAINT, INVERSE, ITALIC, UNDERLINE};

const MOST_COUNT: usize = 100_000;

impl Screen {
    pub(super) fn finish_command(&mut self, sign: char) {
        let body = std::mem::take(&mut self.sequence);
        let (mark, body) = match body.chars().next() {
            Some(first @ ('?' | '>' | '=' | '<')) => (Some(first), &body[1..]),
            _ => (None, body.as_str()),
        };
        // A sign like "$", " " or "!" makes it another command, none of which is needed.
        if body.chars().any(|c| (' '..='/').contains(&c)) {
            return;
        }
        let numbers: Vec<usize> = body.split(';').map(|part| part.split(':').next().and_then(|n| n.parse().ok()).unwrap_or(0)).collect();
        match mark {
            Some('?') => self.set_mode(sign, &numbers),
            None => self.run(sign, &numbers, body),
            _ => {}
        }
    }

    fn run(&mut self, sign: char, numbers: &[usize], body: &str) {
        let number = |at: usize, otherwise: usize| numbers.get(at).copied().filter(|n| *n > 0).map_or(otherwise, |n| n.min(MOST_COUNT));
        let (count, first) = (number(0, 1), numbers.first().copied().unwrap_or(0));
        let ((x, y), (top, bottom)) = (self.cursor, self.region);
        let is_in_region = (top..=bottom).contains(&y);
        match sign {
            'A' => self.move_to(x, y.saturating_sub(count).max(if y >= top { top } else { 0 })),
            'B' | 'e' => self.move_to(x, (y + count).min(if y <= bottom { bottom } else { self.rows - 1 })),
            'C' | 'a' => self.move_to(x + count, y),
            'D' => self.move_to(x.saturating_sub(count), y),
            'E' => self.move_to(0, y + count),
            'F' => self.move_to(0, y.saturating_sub(count)),
            'G' | '`' => self.move_to(count - 1, y),
            'd' => self.move_to(x, count - 1),
            'H' | 'f' => self.move_to(number(1, 1) - 1, count - 1),
            'J' => self.erase_screen(first),
            'K' => self.erase_line(first),
            'X' => self.erase(y, x, x + count),
            'P' => self.delete_signs(count),
            '@' => self.insert_signs(count),
            'L' if is_in_region => self.shift_down(y, count),
            'M' if is_in_region => self.shift_up(y, count, false),
            'S' => self.scroll_up(count),
            'T' => self.shift_down(top, count),
            'r' => self.set_region(count - 1, number(1, self.rows) - 1),
            's' => self.saved = (self.cursor, self.pen),
            'u' => self.restore_cursor(),
            'm' => self.set_pen(body),
            'n' if first == 6 => self.replies.push(format!("\x1B[{};{}R", y + 1, x + 1)),
            'n' if first == 5 => self.replies.push("\x1B[0n".into()),
            'c' => self.replies.push("\x1B[?61;22c".into()),
            _ => {}
        }
    }

    fn set_mode(&mut self, sign: char, numbers: &[usize]) {
        let is_on = match sign { 'h' => true, 'l' => false, _ => return };
        for mode in numbers {
            match mode {
                1 => self.uses_application_cursor = is_on,
                7 => self.wraps = is_on,
                25 => self.is_cursor_visible = is_on,
                2004 => self.brackets_paste = is_on,
                47 | 1047 | 1049 => self.switch_screen(is_on),
                _ => {}
            }
        }
    }

    /// Programs that fill the window use a second screen without history.
    fn switch_screen(&mut self, is_other: bool) {
        if is_other && self.main.is_none() {
            self.saved = (self.cursor, self.pen);
            let blank = vec![vec![Cell::BLANK; self.cols]; self.rows];
            self.main = Some(std::mem::replace(&mut self.lines, blank));
        } else if let Some(main) = self.main.take_if(|_| !is_other) {
            self.lines = main;
            self.restore_cursor();
        } else {
            return;
        }
        self.region = (0, self.rows - 1);
    }

    fn set_region(&mut self, first: usize, last: usize) {
        let last = last.min(self.rows - 1);
        if first < last {
            self.region = (first, last);
            self.move_to(0, 0);
        }
    }

    fn erase(&mut self, row: usize, from: usize, to: usize) {
        let (end, fill) = (to.min(self.cols), self.fill());
        self.lines[row][from.min(end)..end].fill(fill);
    }

    fn erase_line(&mut self, mode: usize) {
        self.is_wrap_pending = false;
        let (x, y) = self.cursor;
        self.erase(y, if mode == 0 { x } else { 0 }, if mode == 1 { x + 1 } else { self.cols });
    }

    fn erase_screen(&mut self, mode: usize) {
        if mode == 3 {
            return self.history.clear();
        }
        if mode != 2 {
            self.erase_line(mode);
        }
        for row in (if mode == 0 { self.cursor.1 + 1 } else { 0 })..(if mode == 1 { self.cursor.1 } else { self.rows }) {
            self.erase(row, 0, self.cols);
        }
    }

    fn delete_signs(&mut self, count: usize) {
        let ((x, y), fill) = (self.cursor, self.fill());
        let count = count.min(self.cols - x);
        self.lines[y].drain(x..x + count);
        self.lines[y].resize(self.cols, fill);
    }

    fn insert_signs(&mut self, count: usize) {
        let ((x, y), fill) = (self.cursor, self.fill());
        let count = count.min(self.cols - x);
        self.lines[y].truncate(self.cols - count);
        self.lines[y].splice(x..x, std::iter::repeat_n(fill, count));
    }

    fn set_pen(&mut self, body: &str) {
        // "38:2::r:g:b" is the same as "38;2;r;g;b"; the empty part is a colour space nobody uses.
        let numbers: Vec<usize> = body.replace("::", ":").split([';', ':']).map(|n| n.parse().unwrap_or(0)).collect();
        let pen = &mut self.pen;
        let mut at = 0;
        while let Some(&number) = numbers.get(at) {
            match number {
                0 => *pen = Cell::BLANK,
                1 => pen.style |= BOLD,
                2 => pen.style |= FAINT,
                3 => pen.style |= ITALIC,
                4 => pen.style |= UNDERLINE,
                7 => pen.style |= INVERSE,
                22 => pen.style &= !(BOLD | FAINT),
                23 => pen.style &= !ITALIC,
                24 => pen.style &= !UNDERLINE,
                27 => pen.style &= !INVERSE,
                30..=37 => pen.fore = Colour::Palette(number as u8 - 30),
                38 => pen.fore = colour(&numbers, &mut at).unwrap_or(pen.fore),
                39 => pen.fore = Colour::Usual,
                40..=47 => pen.back = Colour::Palette(number as u8 - 40),
                48 => pen.back = colour(&numbers, &mut at).unwrap_or(pen.back),
                49 => pen.back = Colour::Usual,
                90..=97 => pen.fore = Colour::Palette(number as u8 - 82),
                100..=107 => pen.back = Colour::Palette(number as u8 - 92),
                _ => {}
            }
            at += 1;
        }
    }
}

fn colour(numbers: &[usize], at: &mut usize) -> Option<Colour> {
    let rest = &numbers[*at + 1..];
    match *rest {
        [5, number, ..] => {
            *at += 2;
            Some(Colour::Palette(number as u8))
        }
        [2, red, green, blue, ..] => {
            *at += 4;
            Some(Colour::Rgb(red as u8, green as u8, blue as u8))
        }
        _ => None,
    }
}
