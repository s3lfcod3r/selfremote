//! Turns the messages of the other side into mouse and keyboard actions.
use crate::bridge::ControlEvent;

/// What browsers and Windows count for one step of a wheel.
const NOTCH: f32 = 120.0;
const NOTCH_PER_LINE: f32 = 40.0;
const NOTCH_PER_PIXEL: f32 = 3.5;
/// One message can not turn the wheel further than this.
const MOST_STEPS: i32 = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Press { pub code: u32, pub is_down: bool, pub is_repeat: bool, pub modifiers: u32 }

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Move { x: f32, y: f32 },
    /// 0 left, 1 right, 2 middle
    Button { button: u32, is_down: bool },
    /// Whole steps, and the same way in pixels for systems that can scroll smoothly.
    Wheel { right: i32, up: i32, pixels: Option<(f32, f32)> },
    Key(Press),
    Text(String),
}

pub trait Injector: Send {
    fn inject(&mut self, action: Action);
    /// Nothing may stay pressed once the other side is not allowed to let go of it.
    fn release_all(&mut self);
}

#[derive(Default)]
pub struct Translator { rest: (f32, f32) }

impl Translator {
    pub fn translate(&mut self, e: ControlEvent) -> Vec<Action> {
        let is_place = e.x.is_finite() && e.y.is_finite();
        match e.kind.as_str() {
            "mouse" if is_place => {
                let to = Action::Move { x: e.x, y: e.y };
                match e.event_type {
                    0 | 3 => vec![to],
                    1 | 2 => vec![to, Action::Button { button: e.button, is_down: e.event_type == 1 }],
                    _ => vec![],
                }
            }
            "scroll" if is_place => {
                let wheel = self.wheel(&e);
                [Some(Action::Move { x: e.x, y: e.y }), wheel].into_iter().flatten().collect()
            }
            "key" => e.key_code.map(|code| Action::Key(Press { code, is_down: e.is_down, is_repeat: e.is_repeat, modifiers: e.modifiers }))
                .into_iter().collect(),
            "text_commit" => e.text.filter(|t| !t.is_empty()).map(Action::Text).into_iter().collect(),
            _ => vec![],
        }
    }

    fn wheel(&mut self, e: &ControlEvent) -> Option<Action> {
        if !(e.delta_x.is_finite() && e.delta_y.is_finite()) {
            return None;
        }
        let unit = if e.is_continuous { NOTCH_PER_PIXEL } else { NOTCH_PER_LINE };
        let turn = |rest: &mut f32, delta: f32| {
            // A change of direction counts at once.
            if *rest * delta < 0.0 {
                *rest = 0.0;
            }
            *rest += delta * unit;
            let steps = (*rest / NOTCH).trunc();
            *rest -= steps * NOTCH;
            (steps as i32).clamp(-MOST_STEPS, MOST_STEPS)
        };
        let (right, up) = (turn(&mut self.rest.0, -e.delta_x), turn(&mut self.rest.1, e.delta_y));
        let pixels = e.is_continuous.then_some((-e.delta_x * NOTCH_PER_PIXEL, e.delta_y * NOTCH_PER_PIXEL));
        (right != 0 || up != 0 || pixels.is_some()).then_some(Action::Wheel { right, up, pixels })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scroll(delta_y: f32, is_continuous: bool) -> ControlEvent {
        ControlEvent { kind: "scroll".into(), delta_y, is_continuous, ..Default::default() }
    }

    #[test]
    fn three_lines_are_one_step() {
        let steps = Translator::default().translate(scroll(-3.0, false));
        assert_eq!(steps[1], Action::Wheel { right: 0, up: -1, pixels: None });
    }

    #[test]
    fn small_movements_add_up() {
        let mut t = Translator::default();
        let steps: i32 = (0..40).filter_map(|_| match t.translate(scroll(2.0, true)).pop() {
            Some(Action::Wheel { up, .. }) => Some(up),
            _ => None,
        }).sum();
        assert_eq!(steps, 2); // 40 * 2 * 3.5 = 280
    }

    #[test]
    fn broken_numbers_do_nothing() {
        let e = ControlEvent { kind: "mouse".into(), x: f32::NAN, event_type: 1, ..Default::default() };
        assert!(Translator::default().translate(e).is_empty());
    }
}
