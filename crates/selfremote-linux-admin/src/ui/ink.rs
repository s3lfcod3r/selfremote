//! Drawing with the mouse on the other screen. The line is visible here at once; the picture with it comes a moment later.
use std::time::{Duration, Instant};

use iced::advanced::mouse::{self, Button};
use iced::widget::canvas::{Action, Event, Frame, LineCap, LineJoin, Path, Stroke};
use iced::{window, Color, Point};

use super::Message;
use crate::logic::pen::Line;
use crate::logic::picture::Frame as Place;
use crate::session::Control;

/// Until the line has arrived in the picture.
const KEEP: Duration = Duration::from_millis(500);
/// On the other screen.
const WIDTH: f32 = 5.0;
const THINNEST: f32 = 2.5;
const EDGE: f32 = 2.0;
const COLOR: Color = Color::from_rgb8(0x2D, 0xD4, 0xBF);
const DARK: Color = Color::from_rgba8(4, 17, 13, 0.7);

#[derive(Default)]
pub struct Ink { line: Option<Line>, done: Vec<(Vec<(f32, f32)>, Instant)> }

impl Ink {
    /// `at`: a place in the picture, 0 to 1. None beside it.
    pub fn update(&mut self, event: &Event, at: Option<(f32, f32)>, is_inside: bool, control: &Control) -> Option<Action<Message>> {
        let now = Instant::now();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) if is_inside && self.line.is_none() => self.begin(at?, control, now),
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let line = self.line.as_mut()?;
                line.add(at?);
                if line.is_full() {
                    self.finish(Some(control));
                    self.begin(at?, control, now);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) => { self.line.as_ref()?; self.finish(Some(control)); }
            Event::Window(window::Event::Unfocused) => self.finish(Some(control)),
            Event::Window(window::Event::RedrawRequested(_)) => return self.go_on(control, now),
            _ => return None,
        }
        Some(Action::request_redraw())
    }

    fn begin(&mut self, at: (f32, f32), control: &Control, now: Instant) {
        let mut line = Line::new(control.next_line());
        line.add(at);
        control.draw(line.take(false, now));
        self.line = Some(line);
    }

    /// Sends what is due and says when to look again.
    fn go_on(&mut self, control: &Control, now: Instant) -> Option<Action<Message>> {
        self.done.retain(|d| now < d.1);
        if let Some(line) = self.line.as_mut().filter(|l| l.due(now).is_some_and(|at| at <= now)) { control.draw(line.take(false, now)); }
        let next = self.line.as_ref().and_then(|l| l.due(now)).into_iter().chain(self.done.iter().map(|d| d.1)).min()?;
        Some(Action::request_redraw_at(next))
    }

    pub fn finish(&mut self, control: Option<&Control>) {
        let Some(mut line) = self.line.take() else { return };
        let now = Instant::now();
        if let Some(control) = control { control.draw(line.take(true, now)); }
        self.done.push((line.points, now + KEEP));
    }

    /// `zoom`: how large a point of the other screen is here.
    pub fn paint(&self, frame: &mut Frame, place: Place, zoom: f32) {
        let width = (WIDTH * zoom).max(THINNEST);
        for points in self.done.iter().map(|d| &d.0).chain(self.line.iter().map(|l| &l.points)) {
            let mut points = points.iter().map(|p| Point::new(place.x + p.0 * place.width, place.y + p.1 * place.height));
            let Some(first) = points.next() else { continue };
            let rest: Vec<Point> = points.collect();
            if rest.is_empty() {
                frame.fill(&Path::circle(first, width + EDGE / 2.0), DARK);
                frame.fill(&Path::circle(first, width), COLOR);
                continue;
            }
            let path = Path::new(|path| {
                path.move_to(first);
                rest.iter().for_each(|p| path.line_to(*p));
            });
            for (color, width) in [(DARK, width + EDGE), (COLOR, width)] {
                frame.stroke(&path, Stroke::default().with_color(color).with_width(width).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round));
            }
        }
    }
}
