//! Draws the command line, and turns keys into what it understands.
use std::cell::Cell as Kept;

use iced::keyboard::{self, Key};
use iced::mouse::{self, Button, Cursor, Interaction, ScrollDelta};
use iced::widget::canvas::{Action, Cache, Event, Frame, Geometry, Program, Text};
use iced::widget::text::{LineHeight, Shaping};
use iced::{Color, Font, Pixels, Point, Rectangle, Renderer, Size, Theme};

use super::screen::{held, meaning, plain};
use super::style::{Palette, MONO, MONO_MEDIUM};
use super::{Keyboard, Message};
use crate::logic::keyplan::{key, ALT, CONTROL, META, SHIFT};
use crate::logic::terminal::{rgb, Cell, Colour, BOLD, FAINT, INVERSE, TAIL, UNDERLINE};
use crate::logic::terminal_keys::sequence;
use crate::terminal::Terminal;

const LETTER: f32 = 14.0;
/// IBM Plex Mono: every sign is 600 of 1000 units wide.
const CELL: Size = Size::new(LETTER * 0.6, 19.0);
const EDGE: f32 = 10.0;
const WHEEL_LINES: f32 = 3.0;

const DARK: [[u8; 3]; 16] = [
    [0x2F, 0x39, 0x44], [0xFF, 0x6F, 0x68], [0x3F, 0xB9, 0x50], [0xE3, 0xB3, 0x41], [0x6F, 0xB3, 0xD2], [0xC9, 0x8B, 0xDB], [0x43, 0xD3, 0xAD], [0xC6, 0xD3, 0xDC],
    [0x6B, 0x7D, 0x8B], [0xFF, 0x94, 0x8F], [0x6F, 0xD6, 0x7E], [0xF2, 0xCC, 0x6B], [0x9C, 0xCE, 0xE6], [0xDD, 0xAE, 0xEA], [0x7F, 0xE8, 0xCB], [0xFF, 0xFF, 0xFF],
];
const LIGHT: [[u8; 3]; 16] = [
    [0x1A, 0x22, 0x30], [0xCF, 0x2F, 0x26], [0x1A, 0x7F, 0x37], [0x8A, 0x5C, 0x00], [0x2F, 0x6D, 0x8F], [0x8A, 0x3F, 0xA0], [0x08, 0x77, 0x6A], [0x6A, 0x76, 0x84],
    [0x56, 0x61, 0x6F], [0xB0, 0x22, 0x1A], [0x13, 0x66, 0x2B], [0x70, 0x4A, 0x00], [0x24, 0x58, 0x75], [0x70, 0x30, 0x84], [0x06, 0x60, 0x56], [0x3A, 0x44, 0x52],
];

pub struct Console<'a> { pub terminal: &'a Terminal, pub palette: Palette, pub is_dark: bool, pub has_keyboard: bool }

/// Line and column.
type Spot = (usize, usize);

#[derive(Clone, Copy, PartialEq, Default)]
struct Look { version: u64, back: usize, chosen: Option<(Spot, Spot)>, is_dark: bool, has_keyboard: bool }

#[derive(Default)]
pub struct State { held: u32, back: usize, rest: f32, chosen: Option<(Spot, Spot)>, is_choosing: bool, cache: Cache, drawn: Kept<Look> }

/// How many signs fit.
pub fn cells(size: Size) -> (usize, usize) {
    // A whole number of signs must not get lost to rounding.
    let count = |space: f32, sign: f32| (space / sign + 0.001).max(1.0) as usize;
    (count(size.width - 2.0 * EDGE, CELL.width), count(size.height - EDGE, CELL.height))
}

impl Console<'_> {
    fn first_line(&self, state: &State) -> usize { self.terminal.screen.history_count() - state.back.min(self.terminal.screen.history_count()) }

    fn spot(&self, state: &State, bounds: Rectangle, at: Point) -> Spot {
        let (cols, rows) = self.terminal.screen.size();
        let row = ((at.y - bounds.y - EDGE / 2.0) / CELL.height).clamp(0.0, rows as f32 - 1.0) as usize;
        let col = ((at.x - bounds.x - EDGE) / CELL.width).round().clamp(0.0, cols as f32) as usize;
        (self.first_line(state) + row, col)
    }

    fn chosen_text(&self, chosen: (Spot, Spot)) -> String {
        let (from, to) = ordered(chosen);
        let all: Vec<String> = (from.0..=to.0).map(|line| {
            self.terminal.screen.text(line, if line == from.0 { from.1 } else { 0 }, if line == to.0 { to.1 } else { usize::MAX })
        }).collect();
        all.join("\n")
    }

    fn colour(&self, colour: Colour, usual: Color) -> Color {
        let [r, g, b] = match colour {
            Colour::Usual => return usual,
            Colour::Palette(number) => rgb(number, if self.is_dark { &DARK } else { &LIGHT }),
            Colour::Rgb(r, g, b) => [r, g, b],
        };
        Color::from_rgb8(r, g, b)
    }

    fn draw_line(&self, frame: &mut Frame, line: &[Cell], y: f32) {
        let mut start = 0;
        while start < line.len() {
            let first = line[start];
            let is_simple = |c: &Cell| c.sign.is_ascii() && c.style & TAIL == 0;
            let looks_same = |c: &Cell| (c.fore, c.back, c.style) == (first.fore, first.back, first.style);
            // Signs from another font may be wider, so each of them starts at its own place.
            let end = if is_simple(&first) { start + line[start..].iter().take_while(|c| is_simple(c) && looks_same(c)).count() } else { start + 1 };
            let x = EDGE + start as f32 * CELL.width;
            let (mut fore, mut back) = (self.colour(first.fore, self.palette.text), self.colour(first.back, self.palette.card));
            if first.style & INVERSE != 0 { std::mem::swap(&mut fore, &mut back); }
            if first.style & FAINT != 0 { fore = fore.scale_alpha(0.6); }
            let size = Size::new((end - start) as f32 * CELL.width, CELL.height);
            if back != self.palette.card { frame.fill_rectangle(Point::new(x, y), size, back); }
            if first.style & UNDERLINE != 0 { frame.fill_rectangle(Point::new(x, y + CELL.height - 2.0), Size::new(size.width, 1.0), fore); }
            let words: String = line[start..end].iter().filter(|c| c.style & TAIL == 0).map(|c| c.sign).collect();
            if !words.trim().is_empty() { frame.fill_text(sign(words, Point::new(x, y), fore, if first.style & BOLD != 0 { MONO_MEDIUM } else { MONO })); }
            start = end;
        }
    }
}

fn sign(content: String, position: Point, color: Color, font: Font) -> Text {
    let shaping = if content.is_ascii() { Shaping::Basic } else { Shaping::Advanced };
    Text { content, position, color, font, size: Pixels(LETTER), line_height: LineHeight::Absolute(Pixels(CELL.height)), shaping, ..Text::default() }
}

fn ordered((a, b): (Spot, Spot)) -> (Spot, Spot) { if a <= b { (a, b) } else { (b, a) } }

impl Program<Message> for Console<'_> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                let spot = self.spot(state, bounds, cursor.position_over(bounds)?);
                (state.chosen, state.is_choosing) = (Some((spot, spot)), true);
                Some(Action::publish(Message::Keyboard(Keyboard::Console)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.is_choosing => {
                let to = self.spot(state, bounds, cursor.position()?);
                state.chosen = state.chosen.map(|(from, _)| (from, to));
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) if state.is_choosing => {
                state.is_choosing = false;
                state.chosen = state.chosen.filter(|(from, to)| from != to);
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                state.rest += match delta { ScrollDelta::Lines { y, .. } => y * WHEEL_LINES, ScrollDelta::Pixels { y, .. } => y / CELL.height };
                let lines = state.rest.trunc();
                state.rest -= lines;
                state.back = state.back.saturating_add_signed(lines as isize).min(self.terminal.screen.history_count());
                Some(Action::request_redraw().and_capture())
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => { state.held = held(*modifiers); None }
            Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, modifiers, text, .. }) if self.has_keyboard => {
                state.held = held(*modifiers);
                self.on_key(state, pressed, text.as_deref())
            }
            _ => None,
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: Cursor) -> Vec<Geometry> {
        let look = Look { version: self.terminal.version, back: state.back, chosen: state.chosen, is_dark: self.is_dark, has_keyboard: self.has_keyboard };
        if state.drawn.replace(look) != look { state.cache.clear(); }
        let drawn = state.cache.draw(renderer, bounds.size(), |frame| {
            let (screen, first) = (&self.terminal.screen, self.first_line(state));
            let y = |line: usize| EDGE / 2.0 + (line - first) as f32 * CELL.height;
            let lines = first..(first + screen.size().1).min(screen.total_lines());
            for line in lines.clone() { self.draw_line(frame, screen.line(line), y(line)); }
            if let Some((from, to)) = state.chosen.map(ordered) {
                for line in lines.clone().filter(|l| (from.0..=to.0).contains(l)) {
                    let (start, end) = (if line == from.0 { from.1 } else { 0 }, if line == to.0 { to.1 } else { screen.size().0 });
                    let size = Size::new(end.saturating_sub(start) as f32 * CELL.width, CELL.height);
                    frame.fill_rectangle(Point::new(EDGE + start as f32 * CELL.width, y(line)), size, self.palette.accent.scale_alpha(0.35));
                }
            }
            let (column, row) = screen.cursor();
            let line = screen.history_count() + row;
            if screen.is_cursor_visible && lines.contains(&line) {
                let at = Point::new(EDGE + column as f32 * CELL.width, y(line));
                let size = if self.has_keyboard { CELL } else { Size::new(CELL.width, 2.0) };
                let at = if self.has_keyboard { at } else { Point::new(at.x, at.y + CELL.height - 2.0) };
                frame.fill_rectangle(at, size, self.palette.accent.scale_alpha(0.7));
            }
        });
        vec![drawn]
    }

    fn mouse_interaction(&self, _: &State, bounds: Rectangle, cursor: Cursor) -> Interaction {
        if cursor.is_over(bounds) { Interaction::Text } else { Interaction::default() }
    }
}

impl Console<'_> {
    fn on_key(&self, state: &mut State, pressed: &Key, text: Option<&str>) -> Option<Action<Message>> {
        let (special, letter) = meaning(pressed);
        let (small, both) = (letter.to_lowercase(), CONTROL | SHIFT);
        if (state.held == both && small == "v") || (state.held == SHIFT && special == Some(key::INSERT)) {
            state.back = 0;
            return Some(Action::publish(Message::ConsolePaste).and_capture());
        }
        if (state.held == both && small == "c") || (state.held == CONTROL && special == Some(key::INSERT)) {
            return Some(state.chosen.map_or_else(Action::capture, |chosen| Action::publish(Message::CopyText(self.chosen_text(chosen))).and_capture()));
        }
        if state.held == SHIFT && matches!(special, Some(key::PAGE_UP | key::PAGE_DOWN)) {
            let page = self.terminal.screen.size().1 as isize - 1;
            state.back = state.back.saturating_add_signed(if special == Some(key::PAGE_UP) { page } else { -page }).min(self.terminal.screen.history_count());
            return Some(Action::request_redraw().and_capture());
        }
        if state.held & META != 0 { return None; }
        let typed = sequence(special, letter, state.held, self.terminal.screen.uses_application_cursor).unwrap_or_else(|| {
            let words = plain(text);
            // Alt and a letter reach the shell as Escape and the letter.
            if state.held & ALT != 0 && !words.is_empty() { format!("\x1B{words}") } else { words }
        });
        if typed.is_empty() { return None; }
        (state.back, state.chosen) = (0, None);
        Some(Action::publish(Message::Type(typed)).and_capture())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_the_window() {
        assert_eq!(cells(Size::new(860.0, 280.0)), (100, 14));
        assert_eq!(cells(Size::new(1.0, 1.0)), (1, 1));
        assert_eq!(ordered(((3, 1), (2, 9))), ((2, 9), (3, 1)));
    }
}
