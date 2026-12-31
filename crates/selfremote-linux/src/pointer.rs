//! The shape of the pointer. The picture comes without it, so the other side draws one.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use image::ImageEncoder;

use crate::bridge::Bridge;

/// Names the other side knows. Everything else travels as a picture.
const KINDS: [(&str, &[&str]); 8] = [
    ("arrow", &["left_ptr", "default", "arrow", "top_left_arrow"]),
    ("ibeam", &["xterm", "text", "ibeam"]),
    ("pointing_hand", &["hand1", "hand2", "pointer", "pointing_hand"]),
    ("resize_lr", &["sb_h_double_arrow", "ew-resize", "col-resize", "e-resize", "w-resize", "h_double_arrow", "split_h"]),
    ("resize_ud", &["sb_v_double_arrow", "ns-resize", "row-resize", "n-resize", "s-resize", "v_double_arrow", "split_v"]),
    ("open_hand", &["openhand", "grab"]),
    ("closed_hand", &["closedhand", "grabbing"]),
    ("crosshair", &["crosshair", "cross"]),
];

pub struct Shape { pub width: u32, pub height: u32, pub hot: (u32, u32), /** straight RGBA */ pub rgba: Vec<u8> }

pub struct PointerSender { bridge: Arc<Bridge>, last: Option<u64>, shown: Option<(String, Vec<u8>, (f32, f32))> }

impl PointerSender {
    pub fn new(bridge: Arc<Bridge>) -> Self {
        Self { bridge, last: None, shown: None }
    }

    /// For somebody who was not there the first time.
    pub fn repeat(&self) {
        if let Some((kind, png, hot)) = &self.shown {
            self.bridge.send_pointer(kind, png, *hot);
        }
    }

    pub fn send(&mut self, name: &str, shape: &Shape) {
        let mut hasher = DefaultHasher::new();
        (name, shape.hot, &shape.rgba).hash(&mut hasher);
        let id = hasher.finish();
        if self.last.replace(id) == Some(id) {
            return;
        }
        self.shown = match kind_of(name).or_else(|| is_text_bar(shape).then_some("ibeam")) {
            Some(kind) => Some((kind.to_string(), Vec::new(), (0.0, 0.0))),
            None => png(shape).map(|png| ("custom".to_string(), png, (shape.hot.0 as f32, shape.hot.1 as f32))),
        };
        self.repeat();
    }
}

fn kind_of(name: &str) -> Option<&'static str> {
    KINDS.iter().find(|(_, names)| names.contains(&name)).map(|(kind, _)| *kind)
}

/// Not every system tells the name. A bar for text is high, narrow and held in the middle; a phone opens its keyboard for it.
fn is_text_bar(shape: &Shape) -> bool {
    let visible = shape.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 127)
        .map(|(i, _)| (i as u32 % shape.width.max(1), i as u32 / shape.width.max(1)));
    let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
    for (x, y) in visible {
        (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
    }
    if left > right || top > bottom {
        return false;
    }
    let (width, height) = (right - left + 1, bottom - top + 1);
    let is_middle = shape.hot.1 > top + height / 4 && shape.hot.1 < bottom - height / 4 && shape.hot.0 >= left && shape.hot.0 <= right;
    height >= 12 && width * 2 <= height && is_middle
}

fn png(shape: &Shape) -> Option<Vec<u8>> {
    if shape.rgba.len() != shape.width as usize * shape.height as usize * 4 || shape.rgba.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&shape.rgba, shape.width, shape.height, image::ExtendedColorType::Rgba8).ok()?;
    Some(out)
}

/// Systems keep colors already multiplied with their opacity, a PNG does not.
pub fn straight(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
    let part = |c: u8| (u32::from(c) * 255 / u32::from(a)).min(255) as u8;
    [part(r), part(g), part(b), a]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(width: u32, height: u32, hot: (u32, u32), is_on: impl Fn(u32, u32) -> bool) -> Shape {
        let rgba = (0..width * height).flat_map(|i| [0, 0, 0, if is_on(i % width, i / width) { 255 } else { 0 }]).collect();
        Shape { width, height, hot, rgba }
    }

    #[test]
    fn knows_names_and_text_bars() {
        assert_eq!(kind_of("xterm"), Some("ibeam"));
        assert_eq!(kind_of("fancy"), None);
        assert!(is_text_bar(&shape(24, 24, (12, 12), |x, y| (10..=14).contains(&x) && (3..=20).contains(&y))));
        assert!(!is_text_bar(&shape(24, 24, (0, 0), |x, y| x <= y / 2)));
        assert!(!is_text_bar(&shape(24, 24, (0, 0), |_, _| false)));
    }

    #[test]
    fn writes_a_png() {
        assert!(png(&shape(8, 8, (0, 0), |_, _| true)).unwrap().starts_with(b"\x89PNG"));
        assert_eq!(straight(64, 0, 0, 128), [127, 0, 0, 128]);
    }
}
