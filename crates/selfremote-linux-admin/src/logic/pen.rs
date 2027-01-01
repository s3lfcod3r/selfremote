//! A line that is drawn on the other screen: keeps its points and hands out the new ones in pieces. Places are parts of the picture, 0 to 1.
use std::time::{Duration, Instant};

pub const SEND_PAUSE: Duration = Duration::from_millis(40);
/// x and y of 256 places.
const MOST_IN_MESSAGE: usize = 512;
const MOST_POINTS: usize = 4000;
const SMALLEST_STEP: f32 = 0.0008;

#[derive(Clone, PartialEq, Debug)]
pub struct Piece { pub id: u32, pub points: Vec<f32>, pub is_done: bool }

pub struct Line { id: u32, pub points: Vec<(f32, f32)>, waiting: Vec<f32>, sent_at: Option<Instant> }

impl Line {
    pub fn new(id: u32) -> Self { Self { id, points: Vec::new(), waiting: Vec::new(), sent_at: None } }

    pub fn is_full(&self) -> bool { self.points.len() >= MOST_POINTS }

    pub fn add(&mut self, at: (f32, f32)) {
        let is_near = self.points.last().is_some_and(|l| (l.0 - at.0).hypot(l.1 - at.1) < SMALLEST_STEP);
        if self.is_full() || is_near { return; }
        self.points.push(at);
        self.waiting.extend([at.0, at.1]);
    }

    /// When the next piece may go. None while there is nothing new.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        (!self.waiting.is_empty()).then(|| self.sent_at.map_or(now, |at| at + SEND_PAUSE))
    }

    pub fn take(&mut self, is_done: bool, now: Instant) -> Vec<Piece> {
        self.sent_at = Some(now);
        let waiting = std::mem::take(&mut self.waiting);
        let mut pieces: Vec<Piece> = waiting.chunks(MOST_IN_MESSAGE).map(|points| Piece { id: self.id, points: points.to_vec(), is_done: false }).collect();
        if is_done {
            match pieces.last_mut() {
                Some(last) => last.is_done = true,
                None => pieces.push(Piece { id: self.id, points: Vec::new(), is_done }),
            }
        }
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_out_only_what_is_new() {
        let (mut line, now) = (Line::new(7), Instant::now());
        assert_eq!(line.due(now), None);
        line.add((0.1, 0.2));
        line.add((0.1, 0.2001));
        line.add((0.3, 0.2));
        assert_eq!(line.due(now), Some(now));
        assert_eq!(line.take(false, now), [Piece { id: 7, points: vec![0.1, 0.2, 0.3, 0.2], is_done: false }]);
        assert_eq!(line.due(now), None);
        line.add((0.4, 0.2));
        assert_eq!(line.due(now), Some(now + SEND_PAUSE));
        assert_eq!(line.take(true, now), [Piece { id: 7, points: vec![0.4, 0.2], is_done: true }]);
        assert_eq!(line.take(true, now), [Piece { id: 7, points: vec![], is_done: true }], "the end is always told");
        assert_eq!(line.points.len(), 3);
    }

    #[test]
    fn long_lines_come_in_pieces_and_have_an_end() {
        let (mut line, now) = (Line::new(1), Instant::now());
        for i in 0..MOST_POINTS + 10 { line.add((if i % 2 == 0 { 0.0 } else { 1.0 }, 0.5)); }
        assert!(line.is_full());
        let pieces = line.take(true, now);
        assert!(pieces.iter().all(|p| p.points.len() <= MOST_IN_MESSAGE && p.points.len() % 2 == 0));
        assert_eq!(pieces.iter().map(|p| p.points.len()).sum::<usize>(), MOST_POINTS * 2);
        assert_eq!(pieces.iter().filter(|p| p.is_done).count(), 1);
    }
}
