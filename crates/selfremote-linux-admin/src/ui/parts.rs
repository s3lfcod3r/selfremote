//! Pieces that several pages use.
use iced::widget::text::LineHeight;
use iced::widget::{button, column, container, row, space, text, text_input, tooltip};
use iced::{Border, Center, Color, Element, Fill, Pixels};

use super::icons::{self, icon};
use super::style::{button_style, Look, Palette, MONO, NORMAL, SEMIBOLD};
use super::{App, Message};
use crate::desk::Purpose;
use crate::save::Saving;
use crate::texts;

pub type Part<'a> = Element<'a, Message>;

pub const SPEAKER: &str = "M4,9H8L13,5V19L8,15H4Z M16,9A4,4 0 0 1 16,15 M18.5,6.5A8,8 0 0 1 18.5,17.5";
pub const FOLDER: &str = "M3,7A2,2 0 0 1 5,5H9L11,7H19A2,2 0 0 1 21,9V17A2,2 0 0 1 19,19H5A2,2 0 0 1 3,17Z";
pub const KEYBOARD: &str = "M4,6H20A2,2 0 0 1 22,8V16A2,2 0 0 1 20,18H4A2,2 0 0 1 2,16V8A2,2 0 0 1 4,6Z M6,10H6.01 M10,10H10.01 M14,10H14.01 M18,10H18.01 M8,14H16";
pub const FULL: &str = "M4,9V4H9 M15,4H20V9 M20,15V20H15 M9,20H4V15";
pub const SAVE: &str = "M12,4V15 M7,10.5L12,15.5L17,10.5 M5,19H19";
pub const PLUS: &str = "M12,5V19 M5,12H19";
pub const TRASH: &str = "M5,7H19 M9,7V5H15V7 M7,7L8,19H16L17,7 M10.5,10.5V16 M13.5,10.5V16";
pub const BACK: &str = "M14,6L8,12L14,18";
pub const CHECK: &str = "M5,12.5L10,17.5L19,7.5";
pub const WARNING: &str = "M12,4L21,19H3Z M12,10V14 M12,16.5H12.01";

pub struct Warn { pub line: Color, pub back: Color }

pub fn warn(app: &App) -> Warn {
    if app.is_dark {
        Warn { line: Color::from_rgb8(0xE3, 0xB3, 0x41), back: Color::from_rgb8(0x25, 0x1F, 0x12) }
    } else {
        Warn { line: Color::from_rgb8(0x9A, 0x67, 0x00), back: Color::from_rgb8(0xFF, 0xF8, 0xE5) }
    }
}

pub fn title<'a>(app: &App, content: impl text::IntoFragment<'a>) -> Part<'a> {
    text(content).size(26).font(SEMIBOLD).color(app.palette().text).width(Fill).align_x(Center).into()
}

pub fn body<'a>(app: &App, content: impl text::IntoFragment<'a>) -> Part<'a> {
    text(content).size(15).line_height(LineHeight::Absolute(Pixels(22.0))).color(app.palette().text_dim).width(Fill).align_x(Center).into()
}

pub fn divider<'a>(p: Palette) -> Part<'a> {
    container(space().height(1)).width(Fill).style(move |_| container::Style { background: Some(p.divider.into()), ..Default::default() }).into()
}

pub fn pressable<'a>(app: &App, content: impl Into<Part<'a>>, look: Look, message: Option<Message>) -> button::Button<'a, Message> {
    let p = app.palette();
    button(content).on_press_maybe(message).style(move |_, status| button_style(p, look, false, status))
}

pub fn big<'a>(app: &App, name: &'a str, look: Look, message: Option<Message>) -> button::Button<'a, Message> {
    pressable(app, container(text(name).size(16).font(SEMIBOLD)).center(Fill), look, message).padding(0).width(Fill).height(46)
}

/// A drawing alone needs a name that appears under the pointer.
pub fn icon_button<'a>(app: &App, drawing: &str, name: impl text::IntoFragment<'a>, message: Message) -> Part<'a> {
    let p = app.palette();
    let face = pressable(app, container(icon(drawing, 18.0, p.text_dim)).center(Fill), Look::Frame, Some(message)).padding(0).width(36).height(36);
    let note = container(text(name).size(12).color(p.text)).padding([4, 8]).style(move |_| card(p.control, p.control_border, 6.0));
    tooltip(face, note, tooltip::Position::Bottom).into()
}

pub fn card(back: Color, line: Color, radius: f32) -> container::Style {
    container::Style { background: Some(back.into()), border: Border { color: line, width: 1.0, radius: radius.into() }, ..Default::default() }
}

pub fn field<'a>(app: &App, hint: &str, value: &str, is_mono: bool, size: f32, on_input: fn(String) -> Message) -> text_input::TextInput<'a, Message> {
    let p = app.palette();
    text_input(hint, value).on_input(on_input).size(size).padding([11, 12]).font(if is_mono { MONO } else { NORMAL }).style(move |_, status| {
        let has_focus = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: p.control.into(), icon: p.text_dim, placeholder: p.text_dim.scale_alpha(0.7), value: p.text, selection: p.accent.scale_alpha(0.4),
            border: Border { color: if has_focus { p.accent } else { p.control_border }, width: if has_focus { 2.0 } else { 1.0 }, radius: 8.0.into() },
        }
    })
}

pub fn warning<'a>(app: &App, content: impl text::IntoFragment<'a>) -> Part<'a> {
    let w = warn(app);
    let words = text(content).size(14).line_height(LineHeight::Absolute(Pixels(20.0))).color(app.palette().text).width(Fill);
    container(row![icon(WARNING, 20.0, w.line), words].spacing(10)).padding(12).width(Fill).style(move |_| card(w.back, w.line.scale_alpha(0.5), 8.0)).into()
}

/// A sentence and what can be done about it.
pub fn note<'a>(app: &App, content: &'a str, action: Option<(&'a str, Message)>) -> Part<'a> {
    let mut all = column![body(app, content)].spacing(14).align_x(Center);
    if let Some((name, message)) = action { all = all.push(big(app, name, Look::Plain, Some(message)).width(200)); }
    container(all).padding(20).center(Fill).into()
}

/// Only on computers that have no window for choosing files.
pub fn typed_path(app: &App, is_for: fn(Purpose) -> bool) -> Option<Part<'_>> {
    let typed = app.typed.as_ref().filter(|t| is_for(t.purpose))?;
    let is_ready = !typed.path.trim().is_empty();
    let mut all = column![
        text(texts::path_hint()).size(13).color(app.palette().text_dim),
        field(app, "/home/…", &typed.path, true, 14.0, Message::Path).on_submit(Message::UsePath),
        row![big(app, texts::cancel(), Look::Plain, Some(Message::DropPath)), big(app, texts::use_it(), Look::Main, is_ready.then_some(Message::UsePath))].spacing(8),
    ].spacing(8);
    if typed.is_missing { all = all.push(warning(app, texts::path_missing())); }
    Some(all.into())
}

pub fn log_part(app: &App) -> Part<'_> {
    let p = app.palette();
    let name = row![icon(icons::FILE, 18.0, p.text), text(texts::save_log()).size(14).font(SEMIBOLD)].spacing(8).align_y(Center);
    let save = pressable(app, name, Look::Plain, (app.saving != Saving::Asking).then_some(Message::SaveLog)).padding([6, 12]);
    let mut all = column![save].spacing(8).width(Fill).align_x(Center);
    for line in log_lines(app.saving) { all = all.push(text(line).size(13).color(p.text_dim).width(Fill).align_x(Center)); }
    all.into()
}

pub fn log_lines(saving: Saving) -> Vec<&'static str> {
    match saving {
        Saving::Idle | Saving::Asking => vec![],
        Saving::Saved => vec![texts::log_saved()],
        Saving::InDownloads => vec![texts::log_saved(), texts::log_in_downloads()],
        Saving::InHome => vec![texts::log_saved(), texts::log_in_home()],
        Saving::Failed => vec![texts::log_failed()],
    }
}
