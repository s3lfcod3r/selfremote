//! The drawings of the help program for Windows.
use iced::widget::svg::{Handle, Svg};
use iced::{Color, ContentFit, Length};

use super::style::Palette;

pub const COPY: &str = "M10,8H18A2,2 0 0 1 20,10V18A2,2 0 0 1 18,20H10A2,2 0 0 1 8,18V10A2,2 0 0 1 10,8Z M16,8V6A2,2 0 0 0 14,4H6A2,2 0 0 0 4,6V14A2,2 0 0 0 6,16H8";
pub const MOUSE: &str = "M12,3A6,6 0 0 1 18,9V15A6,6 0 0 1 6,15V9A6,6 0 0 1 12,3Z M12,7V11";
pub const EYE: &str = "M2,12C5,7 8,5 12,5C16,5 19,7 22,12C19,17 16,19 12,19C8,19 5,17 2,12Z M12,9A3,3 0 1 1 12,15A3,3 0 1 1 12,9Z";
pub const MIC: &str = "M12,3A3,3 0 0 1 15,6V11A3,3 0 0 1 9,11V6A3,3 0 0 1 12,3Z M5,11A7,7 0 0 0 19,11 M12,18V21";
pub const FILE: &str = "M14,3H7A2,2 0 0 0 5,5V19A2,2 0 0 0 7,21H17A2,2 0 0 0 19,19V8Z M14,3V8H19";
pub const TERMINAL: &str = "M5,4H19A2,2 0 0 1 21,6V18A2,2 0 0 1 19,20H5A2,2 0 0 1 3,18V6A2,2 0 0 1 5,4Z M7,9L10,12L7,15 M13,15H17";
pub const MINIMIZE: &str = "M5,12H19";
pub const FOLD: &str = "M6,10L12,16L18,10";
pub const UNFOLD: &str = "M6,14L12,8L18,14";
pub const GRIP: &str = "M9,6H9.01 M15,6H15.01 M9,12H9.01 M15,12H15.01 M9,18H9.01 M15,18H15.01";
pub const CLOSE: &str = "M6,6L18,18 M18,6L6,18";
pub const CHAT: &str = "M4,5H20V16H9L4,20Z";
pub const INFO: &str = "M12,3A9,9 0 1 1 12,21A9,9 0 1 1 12,3Z M12,11V16 M12,8H12.01";

fn hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn mix(under: Color, over: Color, part: f32) -> Color {
    let one = |a: f32, b: f32| a + (b - a) * part;
    Color::from_rgb(one(under.r, over.r), one(under.g, over.g), one(under.b, over.b))
}

pub fn icon<'a>(drawing: &str, size: f32, color: Color) -> Svg<'a> {
    let width = if drawing == GRIP { 3.0 } else { 1.8 };
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{drawing}" fill="none" stroke="{}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#, hex(color));
    Svg::new(Handle::from_memory(text.into_bytes())).width(size).height(size)
}

/// The three pieces behind the number.
pub fn number_tiles<'a>(p: Palette) -> Svg<'a> {
    let [first, second, third] = [(p.wordmark, 0.2), (p.accent, 0.2), (p.accent, 0.36)].map(|(c, part)| hex(mix(p.control, c, part)));
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 370 88" preserveAspectRatio="none"><path fill="{first}" d="M0,0H120.3L108.3,88H10.8Z"/><path fill="{second}" d="M124.8,0H245.2L256.7,88H113.3Z"/><path fill="{third}" d="M249.7,0H370L359.2,88H261.7Z"/></svg>"#);
    Svg::new(Handle::from_memory(text.into_bytes())).width(Length::Fill).height(88).content_fit(ContentFit::Fill)
}

pub fn dot<'a>(color: Color) -> Svg<'a> {
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><circle cx="4.5" cy="4.5" r="4.5" fill="{}"/></svg>"#, hex(color));
    Svg::new(Handle::from_memory(text.into_bytes())).width(9).height(9)
}
