//! Where the window is. Under Wayland only the desktop decides that.
use iced::window::{self, Id};
use iced::{Point, Size, Task};

use super::Message;
use crate::session::is_wayland;
use crate::x11::work_area;

const EDGE_GAP: f32 = 24.0;
/// A desktop that insists on its own size is not asked for ever.
const MOST_TRIES: u32 = 5;

#[derive(Default, Clone, Copy, PartialEq)]
enum Goal { #[default] Middle, Corner, Stay }

pub struct Place { pub scale: f32, goal: Goal, size: Size, tries: u32, at: Option<Point> }

impl Default for Place {
    fn default() -> Self {
        Self { scale: 1.0, goal: Goal::Middle, size: Size::ZERO, tries: 0, at: None }
    }
}

struct Room { left: f32, top: f32, right: f32, bottom: f32 }

impl Place {
    pub fn go_to_corner(&mut self) {
        self.goal = Goal::Corner;
    }

    pub fn go_to_middle(&mut self) {
        self.goal = Goal::Middle;
    }

    pub fn moved(&mut self, to: Point) {
        self.at = Some(to);
    }

    /// The content has a new size. The corner nearest to the edge of the screen stays where it is.
    pub fn fit(&mut self, id: Id, size: Size) -> Task<Message> {
        let size = Size::new(size.width.ceil(), size.height.ceil());
        let goal = std::mem::replace(&mut self.goal, Goal::Stay);
        if size == self.size && goal == Goal::Stay {
            return Task::none();
        }
        let before = std::mem::replace(&mut self.size, size);
        self.tries = 0;
        let resize = window::resize(id, size);
        let target = self.room().and_then(|room| target(goal, before, size, self.at, &room));
        match target {
            Some(to) => {
                self.at = Some(to);
                Task::batch([resize, window::move_to(id, to)])
            }
            None => resize,
        }
    }

    /// The answer of the desktop to an older size can come after the newest one.
    pub fn resized(&mut self, id: Id, to: Size) -> Task<Message> {
        let is_right = (to.width - self.size.width).abs() < 2.0 && (to.height - self.size.height).abs() < 2.0;
        if is_right || self.size == Size::ZERO || self.tries >= MOST_TRIES {
            return Task::none();
        }
        self.tries += 1;
        window::resize(id, self.size)
    }

    fn room(&self) -> Option<Room> {
        if is_wayland() {
            return None;
        }
        let area = work_area()?;
        let scale = |v: f32| v / self.scale.max(0.5);
        Some(Room {
            left: scale(area.x as f32), top: scale(area.y as f32),
            right: scale(area.x as f32 + area.width as f32), bottom: scale(area.y as f32 + area.height as f32),
        })
    }
}

fn target(goal: Goal, before: Size, size: Size, at: Option<Point>, room: &Room) -> Option<Point> {
    let to = match goal {
        Goal::Corner => Point::new(room.right - size.width - EDGE_GAP, room.bottom - size.height - EDGE_GAP),
        Goal::Middle => Point::new((room.left + room.right - size.width) / 2.0, (room.top + room.bottom - size.height) / 2.0),
        Goal::Stay => {
            let at = at?;
            let is_right = at.x + before.width / 2.0 > (room.left + room.right) / 2.0;
            let is_low = at.y + before.height / 2.0 > (room.top + room.bottom) / 2.0;
            Point::new(if is_right { at.x + before.width - size.width } else { at.x }, if is_low { at.y + before.height - size.height } else { at.y })
        }
    };
    Some(Point::new(to.x.max(room.left), to.y.max(room.top)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_nearest_corner() {
        let room = Room { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
        let (bar, question) = (Size::new(432.0, 160.0), Size::new(432.0, 260.0));
        let corner = target(Goal::Corner, Size::ZERO, bar, None, &room).unwrap();
        assert_eq!(corner, Point::new(1464.0, 896.0));
        assert_eq!(target(Goal::Stay, bar, question, Some(corner), &room), Some(Point::new(1464.0, 796.0)));
        assert_eq!(target(Goal::Stay, bar, question, Some(Point::new(10.0, 10.0)), &room), Some(Point::new(10.0, 10.0)));
    }
}
