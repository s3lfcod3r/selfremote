//! Shows the other screen and passes on what mouse and keyboard do in it.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named, key::Physical, Key, Modifiers};
use iced::advanced::mouse::{self, Button, Cursor, Interaction, ScrollDelta};
use iced::widget::canvas::{Action, Event, Frame, Geometry, Image, Program};
use iced::widget::image::FilterMethod;
use iced::{window, Point, Rectangle, Renderer, Size, Theme};

use super::assist::Act;
use super::ink::Ink;
use super::{Keyboard, Message, Shown};
use crate::bridge::{Click, Mouse};
use crate::logic::event::System;
use crate::logic::keyplan::{self, key, Stroke, ALT, CONTROL, META, SHIFT};
use crate::logic::picture::{fit, Frame as Place};
use crate::session::Control;

/// No more moves than a screen can show.
const MOVE_PAUSE: Duration = Duration::from_millis(12);

/// `control`: None while there is no line. `is_drawing`: mouse and keyboard do nothing over there.
pub struct Remote<'a> {
    pub shown: Option<&'a Shown>, pub control: Option<&'a Control>, pub system: System, pub cursor: &'a str, pub has_keyboard: bool, pub is_drawing: bool,
}

#[derive(Default)]
pub struct State {
    held: u32,
    /// What was sent for a key that is held, so that exactly that is released again.
    pressed: HashMap<Physical, Stroke>,
    buttons: Vec<u32>,
    last_click: Option<mouse::Click>,
    last_move: Option<Instant>,
    next_move: Option<(f32, f32)>,
    ink: Ink,
}

impl Remote<'_> {
    fn draw_with_mouse(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        let control = self.control?;
        if !state.buttons.is_empty() || !state.pressed.is_empty() {
            let at = cursor.position().and_then(|p| self.remote(bounds, p));
            self.let_go(state, at);
        }
        state.next_move = None;
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) = event {
            if !self.has_keyboard { return None; }
            let is_over = matches!(key, Key::Named(Named::Escape));
            return Some(if is_over { Action::publish(Message::Assist(Act::Draw(false))).and_capture() } else { Action::capture() });
        }
        let at = cursor.position().map(|p| (p.x - bounds.x, p.y - bounds.y));
        let place = self.place(bounds)?;
        let is_inside = cursor.is_over(bounds) && at.is_some_and(|(x, y)| (place.x..=place.x + place.width).contains(&x) && (place.y..=place.y + place.height).contains(&y));
        state.ink.update(event, at.and_then(|at| place.remote(at, (1.0, 1.0))), is_inside, control)
    }

    fn place(&self, bounds: Rectangle) -> Option<Place> {
        let picture = self.shown?.picture;
        fit((bounds.width, bounds.height), (picture.0 as f32, picture.1 as f32))
    }

    fn remote(&self, bounds: Rectangle, at: Point) -> Option<(f32, f32)> {
        self.place(bounds)?.remote((at.x - bounds.x, at.y - bounds.y), self.control?.screen())
    }

    fn send(&self, state: &State, kind: Mouse, at: (f32, f32), button: u32, count: u32) {
        if let Some(control) = self.control { control.mouse(Click { kind, at, button, count, held: state.held }); }
    }

    fn flush_move(&self, state: &mut State, now: Instant) {
        let Some(at) = state.next_move.take() else { return };
        state.last_move = Some(now);
        let (kind, button) = state.buttons.last().map_or((Mouse::Move, 0), |b| (Mouse::Drag, *b));
        self.send(state, kind, at, button, 1);
    }

    /// Nothing may stay pressed over there when this window loses the keyboard.
    fn let_go(&self, state: &mut State, at: Option<(f32, f32)>) {
        self.release_keys(state);
        for button in std::mem::take(&mut state.buttons) {
            if let Some(at) = at { self.send(state, Mouse::Up, at, button, 1); }
        }
    }

    fn release_keys(&self, state: &mut State) {
        for (_, stroke) in state.pressed.drain() {
            if let Some(control) = self.control { control.key(stroke, false, false); }
        }
    }

    fn on_mouse(&self, state: &mut State, event: &mouse::Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        let point = cursor.position()?;
        let now = Instant::now();
        match event {
            mouse::Event::CursorMoved { .. } if cursor.is_over(bounds) || !state.buttons.is_empty() => {
                state.next_move = Some(self.remote(bounds, point)?);
                match state.last_move.map(|at| at + MOVE_PAUSE).filter(|at| *at > now) {
                    Some(later) => Some(Action::request_redraw_at(later)),
                    None => { self.flush_move(state, now); None }
                }
            }
            mouse::Event::ButtonPressed(button) if cursor.is_over(bounds) => {
                let button = number(*button)?;
                if let Some(at) = self.remote(bounds, point) {
                    self.flush_move(state, now);
                    let click = mouse::Click::new(point, mouse_button(button), state.last_click);
                    state.last_click = Some(click);
                    state.buttons.push(button);
                    self.send(state, Mouse::Down, at, button, count(&click));
                }
                Some(Action::publish(Message::Keyboard(Keyboard::Screen)).and_capture())
            }
            mouse::Event::ButtonReleased(button) => {
                let button = number(*button)?;
                let index = state.buttons.iter().position(|b| *b == button)?;
                self.flush_move(state, now);
                state.buttons.remove(index);
                self.send(state, Mouse::Up, self.remote(bounds, point)?, button, state.last_click.as_ref().map_or(1, count));
                None
            }
            mouse::Event::WheelScrolled { delta } if cursor.is_over(bounds) => {
                let at = self.remote(bounds, point)?;
                self.flush_move(state, now);
                let (by, is_precise) = match *delta { ScrollDelta::Lines { x, y } => ((x, y), false), ScrollDelta::Pixels { x, y } => ((x, y), true) };
                self.control?.scroll(at, by, is_precise, state.held, self.system);
                Some(Action::capture())
            }
            _ => None,
        }
    }

    fn on_key(&self, state: &mut State, event: &keyboard::Event) -> Option<Action<Message>> {
        match event {
            keyboard::Event::ModifiersChanged(modifiers) => { state.held = held(*modifiers); None }
            keyboard::Event::KeyReleased { physical_key, .. } => {
                if let (Some(stroke), Some(control)) = (state.pressed.remove(physical_key), self.control) { control.key(stroke, false, false); }
                None
            }
            keyboard::Event::KeyPressed { key, physical_key, modifiers, text, repeat, .. } if self.has_keyboard => {
                let control = self.control?;
                state.held = held(*modifiers);
                let (special, letter) = meaning(key);
                match keyplan::action(special, letter, state.held, self.system) {
                    keyplan::Action::Text => control.write(&plain(text.as_deref())),
                    keyplan::Action::Stroke(stroke) => {
                        state.pressed.insert(*physical_key, stroke);
                        control.key(stroke, true, *repeat);
                    }
                    // The clipboard has to be there first. Whoever holds the keys pastes once.
                    keyplan::Action::Paste(stroke) => if !repeat { return Some(Action::publish(Message::Paste(stroke)).and_capture()) },
                }
                Some(Action::capture())
            }
            _ => None,
        }
    }
}

impl Program<Message> for Remote<'_> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        if self.control.is_none() {
            // The other side lets go by itself when the line is gone.
            (state.pressed, state.buttons, state.next_move) = Default::default();
        } else if !self.has_keyboard && !state.pressed.is_empty() {
            self.release_keys(state);
        }
        if self.is_drawing { return self.draw_with_mouse(state, event, bounds, cursor); }
        state.ink.finish(self.control);
        match event {
            Event::Mouse(event) => self.on_mouse(state, event, bounds, cursor),
            Event::Keyboard(event) => self.on_key(state, event),
            Event::Window(window::Event::RedrawRequested(now)) => {
                let due = state.last_move.is_none_or(|at| at + MOVE_PAUSE <= *now);
                if due { self.flush_move(state, *now); None } else { state.next_move.and(state.last_move).map(|at| Action::request_redraw_at(at + MOVE_PAUSE)) }
            }
            Event::Window(window::Event::Unfocused) => {
                let at = cursor.position().and_then(|p| self.remote(bounds, p));
                self.let_go(state, at);
                None
            }
            _ => None,
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: Cursor) -> Vec<Geometry> {
        let (Some(shown), Some(place)) = (self.shown, self.place(bounds)) else { return Vec::new() };
        let mut frame = Frame::new(renderer, bounds.size());
        let area = Rectangle::new(Point::new(place.x, place.y), Size::new(place.width, place.height));
        // The picture already has the size of the window. Only while that changes it is stretched, and then speed counts.
        frame.draw_image(area, Image::new(shown.handle.clone()).filter_method(FilterMethod::Nearest).snap(true));
        if self.is_drawing { state.ink.paint(&mut frame, place, place.width / shown.picture.0.max(1) as f32); }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &State, bounds: Rectangle, cursor: Cursor) -> Interaction {
        if self.control.is_none() || !(cursor.is_over(bounds) || !state.buttons.is_empty()) { return Interaction::default(); }
        if self.is_drawing { return Interaction::Crosshair; }
        match self.cursor {
            "ibeam" => Interaction::Text,
            "pointing_hand" => Interaction::Pointer,
            "resize_lr" => Interaction::ResizingHorizontally,
            "resize_ud" => Interaction::ResizingVertically,
            "open_hand" => Interaction::Grab,
            "closed_hand" => Interaction::Grabbing,
            "crosshair" => Interaction::Crosshair,
            _ => Interaction::Idle,
        }
    }
}

fn number(button: Button) -> Option<u32> {
    match button { Button::Left => Some(0), Button::Right => Some(1), Button::Middle => Some(2), _ => None }
}

fn mouse_button(number: u32) -> Button { [Button::Left, Button::Right, Button::Middle][number as usize] }

fn count(click: &mouse::Click) -> u32 {
    match click.kind() { mouse::click::Kind::Single => 1, mouse::click::Kind::Double => 2, mouse::click::Kind::Triple => 3 }
}

pub fn held(m: Modifiers) -> u32 {
    [(m.shift(), SHIFT), (m.control(), CONTROL), (m.alt(), ALT), (m.logo(), META)].into_iter().filter(|h| h.0).map(|h| h.1).sum()
}

/// What a key writes, without what belongs to shortcuts.
pub fn plain(text: Option<&str>) -> String { text.unwrap_or("").chars().filter(|c| !c.is_control()).collect() }

/// The code of a key that writes nothing, or the letter it stands for.
pub fn meaning(pressed: &Key) -> (Option<u32>, &str) {
    let named = match pressed {
        Key::Character(letter) => return (None, letter.as_str()),
        Key::Named(named) => named,
        Key::Unidentified => return (None, ""),
    };
    let code = match named {
        // Writes something, but is a key in shortcuts.
        Named::Space => return (None, " "),
        Named::Enter => key::RETURN,
        Named::Tab => key::TAB,
        Named::Backspace => key::BACKSPACE,
        Named::Escape => key::ESCAPE,
        Named::Insert => key::INSERT,
        Named::Delete => key::DELETE,
        Named::Home => key::HOME,
        Named::End => key::END,
        Named::PageUp => key::PAGE_UP,
        Named::PageDown => key::PAGE_DOWN,
        Named::ArrowLeft => key::LEFT,
        Named::ArrowRight => key::RIGHT,
        Named::ArrowUp => key::UP,
        Named::ArrowDown => key::DOWN,
        other => {
            const ALL: [Named; 12] = [Named::F1, Named::F2, Named::F3, Named::F4, Named::F5, Named::F6, Named::F7, Named::F8, Named::F9, Named::F10, Named::F11, Named::F12];
            return (ALL.iter().position(|f| f == other).map(|at| key::FUNCTIONS[at]), "");
        }
    };
    (Some(code), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_a_meaning() {
        assert_eq!(meaning(&Key::Named(Named::F4)), (Some(118), ""));
        assert_eq!(meaning(&Key::Character("ö".into())), (None, "ö"));
        assert_eq!(meaning(&Key::Named(Named::Shift)), (None, ""));
        assert_eq!((plain(Some("\u{3}ä")), plain(None)), ("ä".into(), String::new()));
        assert_eq!(held(Modifiers::CTRL | Modifiers::SHIFT), CONTROL | SHIFT);
    }
}
