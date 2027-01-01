//! Numbers about the picture, and where it stands in the window.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(1);
/// After two seconds without a picture there is no number any more.
const STALE: Duration = Duration::from_secs(2);

/// Counts what arrives.
#[derive(Default)]
pub struct Counter { arrivals: VecDeque<(Instant, usize)>, last: Option<Instant> }

impl Counter {
    pub fn add(&mut self, bytes: usize, now: Instant) {
        self.last = Some(now);
        self.arrivals.push_back((now, bytes));
        while self.arrivals.front().is_some_and(|a| now.duration_since(a.0) > STALE) {
            self.arrivals.pop_front();
        }
    }

    /// Pictures and kilobits per second.
    pub fn numbers(&self, now: Instant) -> (u32, u32) {
        let recent = self.arrivals.iter().filter(|a| now.saturating_duration_since(a.0) <= WINDOW);
        let (count, bytes) = recent.fold((0, 0), |(count, bytes), a| (count + 1, bytes + a.1));
        (count, (bytes * 8 / 1000) as u32)
    }

    pub fn last(&self) -> Option<Instant> { self.last }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Frame { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

/// As large as possible, in the middle. None while there is nothing to show.
pub fn fit(view: (f32, f32), picture: (f32, f32)) -> Option<Frame> {
    if [view.0, view.1, picture.0, picture.1].iter().any(|side| !side.is_finite() || *side <= 0.0) {
        return None;
    }
    let scale = (view.0 / picture.0).min(view.1 / picture.1);
    let (width, height) = (picture.0 * scale, picture.1 * scale);
    Some(Frame { x: (view.0 - width) / 2.0, y: (view.1 - height) / 2.0, width, height })
}

impl Frame {
    /// What a point in the view means on the other side. Beside the picture it is the nearest edge.
    pub fn remote(&self, point: (f32, f32), screen: (f32, f32)) -> Option<(f32, f32)> {
        if self.width <= 0.0 || self.height <= 0.0 || screen.0 <= 0.0 || screen.1 <= 0.0 {
            return None;
        }
        let part = |at: f32, start: f32, length: f32| ((at - start) / length).clamp(0.0, 1.0);
        Some((part(point.0, self.x, self.width) * screen.0, part(point.1, self.y, self.height) * screen.1))
    }
}

/// What this side wishes for. 0 leaves it to the other computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Quality { #[default] Automatic, Sharp, Balanced, Saving }

pub struct Wish { pub mode: u32, pub long_edge: u32, pub fps: u32, pub kbps: u32 }

impl Quality {
    pub const ALL: [Self; 4] = [Self::Automatic, Self::Sharp, Self::Balanced, Self::Saving];

    pub fn wish(self) -> Wish {
        let (mode, long_edge, fps, kbps) = match self {
            Self::Automatic => (0, 0, 0, 0),
            Self::Sharp => (1, 2560, 60, 8500),
            Self::Balanced => (2, 1920, 45, 3400),
            Self::Saving => (3, 1280, 30, 1500),
        };
        Wish { mode, long_edge, fps, kbps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_pictures() {
        let (mut counter, start) = (Counter::default(), Instant::now());
        for index in 0..60 { counter.add(1000, start + Duration::from_millis(index * 16)); }
        assert_eq!(counter.numbers(start + Duration::from_millis(990)), (60, 480));
        assert_eq!(counter.numbers(start + Duration::from_secs(10)).0, 0);
        counter.add(1, start + Duration::from_secs(20));
        assert_eq!(counter.arrivals.len(), 1, "old ones do not pile up");
    }

    #[test]
    fn knows_where_the_picture_stands() {
        let frame = fit((1000.0, 1000.0), (2000.0, 1000.0)).unwrap();
        assert_eq!(frame, Frame { x: 0.0, y: 250.0, width: 1000.0, height: 500.0 });
        assert_eq!(frame.remote((500.0, 500.0), (1000.0, 500.0)), Some((500.0, 250.0)));
        assert_eq!(frame.remote((-5.0, 0.0), (1000.0, 500.0)), Some((0.0, 0.0)), "beside the picture it is the edge");
        assert_eq!((fit((0.0, 0.0), (1.0, 1.0)), frame.remote((1.0, 1.0), (0.0, 0.0))), (None, None));
    }
}
