//! What the other person draws: lines that fade on their own, and how they look. Knows nothing about windows.
use std::time::{Duration, Instant};

use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use super::{overlap, Area};

const MOST_LINES: usize = 200;
const MOST_POINTS: usize = 4000;
/// How long a finished line stays as it is, and how it goes then.
const STAYS: Duration = Duration::from_secs(6);
const STEP: Duration = Duration::from_millis(80);
const STEPS: u32 = 6;
/// A line whose end never arrived does not stay forever.
const FORGOTTEN: Duration = Duration::from_secs(30);

/// For a screen of 1080 rows. Larger screens get thicker lines.
const WIDTH: f32 = 5.0;
const RIM: f32 = 1.5;
const DOT: f32 = 7.0;
const USUAL_HEIGHT: f32 = 1080.0;
const TEAL: [u8; 3] = [0x2D, 0xD4, 0xBF];
const DARK: [u8; 3] = [0x0B, 0x2A, 0x27];

struct Line { id: u32, points: Vec<(f32, f32)>, changed: Instant, ended: Option<Instant>, strength: u32 }

impl Line {
    fn fades_at(&self) -> Instant {
        self.ended.map_or(self.changed + FORGOTTEN, |at| at + STAYS)
    }

    /// From STEPS down to 0.
    fn strength(&self, now: Instant) -> u32 {
        match now.checked_duration_since(self.fades_at()) {
            None => STEPS,
            Some(since) => STEPS.saturating_sub(1 + (since.as_millis() / STEP.as_millis()) as u32),
        }
    }

    fn next_change(&self, now: Instant) -> Instant {
        let gone = STEPS - self.strength(now);
        self.fades_at() + STEP * gone
    }
}

/// The lines on one screen, in its pixels.
pub struct Ink { width: u32, height: u32, scale: f32, lines: Vec<Line> }

impl Ink {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, scale: (height as f32 / USUAL_HEIGHT).clamp(1.0, 3.0), lines: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Goes on with the line `id` or begins it. `points`: x, y, x, y … between 0 and 1. Returns what has to be painted.
    pub fn add(&mut self, id: u32, points: &[f32], is_done: bool, now: Instant) -> Option<Area> {
        let mut dirty = None;
        let at = match self.lines.iter().position(|l| l.id == id && l.ended.is_none()) {
            Some(at) => at,
            None if points.len() < 2 => return None,
            None => {
                if self.lines.len() >= MOST_LINES {
                    let oldest = self.lines.remove(0);
                    dirty = self.around(&oldest.points);
                }
                self.lines.push(Line { id, points: Vec::new(), changed: now, ended: None, strength: STEPS });
                self.lines.len() - 1
            }
        };
        let (right, bottom) = (self.width.saturating_sub(1) as f32, self.height.saturating_sub(1) as f32);
        let line = &mut self.lines[at];
        line.changed = now;
        if is_done {
            line.ended = Some(now);
        }
        let before = line.points.len();
        for p in points.chunks_exact(2).take(MOST_POINTS - before) {
            let place = (p[0].clamp(0.0, 1.0) * right, p[1].clamp(0.0, 1.0) * bottom);
            if line.points.last().is_none_or(|l| (l.0 - place.0).abs() + (l.1 - place.1).abs() >= 0.5) {
                line.points.push(place);
            }
        }
        let fresh = (self.lines[at].points.len() > before).then(|| self.around(&self.lines[at].points[before.saturating_sub(1)..])).flatten();
        union(dirty, fresh)
    }

    /// Takes away what is old. Returns what looks different now.
    pub fn fade(&mut self, now: Instant) -> Option<Area> {
        let mut dirty = None;
        for i in 0..self.lines.len() {
            let strength = self.lines[i].strength(now);
            if std::mem::replace(&mut self.lines[i].strength, strength) != strength {
                dirty = union(dirty, self.around(&self.lines[i].points));
            }
        }
        self.lines.retain(|l| l.strength > 0);
        dirty
    }

    /// When `fade` has something to do again.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        self.lines.iter().map(|l| l.next_change(now)).min()
    }

    /// The smallest part of the screen that holds these points with everything drawn around them.
    fn around(&self, points: &[(f32, f32)]) -> Option<Area> {
        let (x, y) = *points.first()?;
        let (left, top, right, bottom) = points.iter().fold((x, y, x, y), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
        let (reach, screen) = (self.reach(), Area { x: 0, y: 0, width: self.width, height: self.height });
        let (x, y) = ((left - reach).floor() as i32, (top - reach).floor() as i32);
        overlap(Area { x, y, width: ((right + reach).ceil() as i32 - x) as u32, height: ((bottom + reach).ceil() as i32 - y) as u32 }, screen)
    }

    fn reach(&self) -> f32 {
        (DOT + RIM) * self.scale + 2.0
    }

    /// One part of the picture, clear where nothing is drawn.
    pub fn paint(&self, part: Area) -> Option<Pixmap> {
        let mut all = Pixmap::new(part.width, part.height)?;
        for line in &self.lines {
            if line.strength == STEPS {
                self.draw(line, part, &mut all);
            } else if line.strength > 0 {
                let mut one = Pixmap::new(part.width, part.height)?;
                self.draw(line, part, &mut one);
                let pale = PixmapPaint { opacity: line.strength as f32 / STEPS as f32, ..Default::default() };
                all.draw_pixmap(0, 0, one.as_ref(), &pale, Transform::identity(), None);
            }
        }
        Some(all)
    }

    fn draw(&self, line: &Line, part: Area, on: &mut Pixmap) {
        let to = Transform::from_translate(-part.x as f32, -part.y as f32);
        let paint = |[r, g, b]: [u8; 3]| {
            let mut paint = Paint { anti_alias: true, ..Default::default() };
            paint.set_color(Color::from_rgba8(r, g, b, 255));
            paint
        };
        if let [(x, y)] = line.points[..] {
            for (radius, color) in [(DOT + RIM, DARK), (DOT, TEAL)] {
                if let Some(circle) = PathBuilder::from_circle(x, y, radius * self.scale) {
                    on.fill_path(&circle, &paint(color), FillRule::Winding, to, None);
                }
            }
            return;
        }
        let Some(path) = self.path(&line.points, part) else { return };
        for (width, color) in [(WIDTH + 2.0 * RIM, DARK), (WIDTH, TEAL)] {
            let stroke = Stroke { width: width * self.scale, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            on.stroke_path(&path, &paint(color), &stroke, to, None);
        }
    }

    /// Only the pieces that reach into `part`: a long line is painted bit by bit.
    fn path(&self, points: &[(f32, f32)], part: Area) -> Option<Path> {
        let reach = self.reach();
        let (left, top) = (part.x as f32 - reach, part.y as f32 - reach);
        let (right, bottom) = (left + part.width as f32 + 2.0 * reach, top + part.height as f32 + 2.0 * reach);
        let (mut path, mut is_going) = (PathBuilder::new(), false);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let is_near = a.0.max(b.0) >= left && a.0.min(b.0) <= right && a.1.max(b.1) >= top && a.1.min(b.1) <= bottom;
            if is_near {
                if !is_going {
                    path.move_to(a.0, a.1);
                }
                path.line_to(b.0, b.1);
            }
            is_going = is_near;
        }
        path.finish()
    }
}

pub fn union(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let right = (a.x + a.width as i32).max(b.x + b.width as i32);
    let bottom = (a.y + a.height as i32).max(b.y + b.height as i32);
    Some(Area { x, y, width: (right - x) as u32, height: (bottom - y) as u32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Area = Area { x: 0, y: 0, width: 1000, height: 1000 };

    fn color(ink: &Ink, x: u32, y: u32) -> [u8; 4] {
        let p = ink.paint(WHOLE).unwrap().pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn a_line_grows_and_has_a_dark_rim() {
        let (mut ink, now) = (Ink::new(1000, 1000), Instant::now());
        ink.add(1, &[0.1, 0.5, 0.2, 0.5], false, now).unwrap();
        let dirty = ink.add(1, &[0.3, 0.5], true, now).unwrap();
        assert!(dirty.x > 180 && dirty.x < 200 && dirty.width < 130, "{dirty:?}");
        assert_eq!(color(&ink, 250, 500), [0x2D, 0xD4, 0xBF, 255]);
        assert!(color(&ink, 250, 496)[1] < 0x60 && color(&ink, 250, 496)[3] > 200);
        assert_eq!(color(&ink, 250, 480)[3], 0);
    }

    #[test]
    fn a_part_looks_like_the_same_part_of_the_whole() {
        let (mut ink, now) = (Ink::new(1000, 1000), Instant::now());
        ink.add(1, &[0.1, 0.1, 0.9, 0.9, 0.9, 0.1, 0.1, 0.9], true, now);
        let part = Area { x: 450, y: 470, width: 90, height: 60 };
        let (whole, piece) = (ink.paint(WHOLE).unwrap(), ink.paint(part).unwrap());
        for (x, y) in [(0, 0), (45, 30), (89, 59), (20, 5)] {
            let (a, b) = (whole.pixel(450 + x, 470 + y).unwrap(), piece.pixel(x, y).unwrap());
            assert!(a.green().abs_diff(b.green()) <= 3 && a.alpha().abs_diff(b.alpha()) <= 3, "{x} {y} {a:?} {b:?}");
        }
    }

    #[test]
    fn a_single_point_is_a_small_circle() {
        let (mut ink, now) = (Ink::new(1000, 1000), Instant::now());
        ink.add(1, &[0.5, 0.5], false, now);
        ink.add(1, &[0.5, 0.5], true, now);
        assert_eq!(color(&ink, 504, 499)[3], 255);
        assert_eq!(color(&ink, 515, 499)[3], 0);
    }

    #[test]
    fn lines_fade_after_their_end() {
        let (mut ink, now) = (Ink::new(1000, 1000), Instant::now());
        ink.add(1, &[0.1, 0.5, 0.2, 0.5], true, now);
        ink.add(2, &[0.1, 0.7, 0.2, 0.7], false, now);
        assert_eq!((ink.fade(now + STAYS - STEP), ink.next(now)), (None, Some(now + STAYS)));
        assert!(ink.fade(now + STAYS).is_some());
        assert!((1..255).contains(&color(&ink, 150, 500)[3]));
        assert_eq!(ink.next(now + STAYS), Some(now + STAYS + STEP));
        ink.fade(now + STAYS + STEP * STEPS);
        assert_eq!((ink.lines.len(), ink.lines[0].id), (1, 2), "the other line is still being drawn");
        ink.fade(now + FORGOTTEN + STEP * STEPS);
        assert!(ink.is_empty() && ink.next(now).is_none());
    }

    #[test]
    fn nobody_can_fill_the_memory() {
        let (mut ink, now) = (Ink::new(1000, 1000), Instant::now());
        for id in 0..MOST_LINES as u32 + 5 {
            ink.add(id, &[0.1, 0.1], true, now);
        }
        assert_eq!((ink.lines.len(), ink.lines[0].id), (MOST_LINES, 5));
        let many: Vec<f32> = (0..512).map(|i| if i % 4 < 2 { 0.1 } else { 0.9 }).collect();
        (0..30).for_each(|_| { ink.add(900, &many, false, now); });
        assert_eq!(ink.lines.last().unwrap().points.len(), MOST_POINTS);
        assert_eq!(ink.add(901, &[], true, now), None);
        assert_eq!(ink.add(902, &[0.5], true, now), None);
    }
}
