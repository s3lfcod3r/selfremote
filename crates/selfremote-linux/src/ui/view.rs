//! What the window shows, built like the one for Windows.
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::LineHeight;
use iced::widget::{button, column, container, image, mouse_area, rich_text, row, scrollable, sensor, space, span, stack, text, toggler, tooltip, MouseArea};
use iced::{mouse, Center, Color, Element, Fill, Padding, Pixels, Shrink};

use super::chat;
use super::icons::{self, icon};
use super::style::{button_style, frame_style, switch_style, Look, Palette, MONO, MONO_MEDIUM, SEMIBOLD, WORDMARK};
use super::{App, Message, View, FULL_WIDTH, SMALL_WIDTH};
use crate::bridge::Tool;
use crate::save::Saving;
use crate::session::ScreenState;
use crate::texts;
use crate::voice::VoiceState;

type Part<'a> = Element<'a, Message>;

const NO_DIGITS: &str = "–––";
const DIGITS: usize = 9;

/// "123 456 789"
pub fn spaced(number: &str) -> String {
    number.as_bytes().chunks(3).map(|c| String::from_utf8_lossy(c)).collect::<Vec<_>>().join(" ")
}

pub fn view(app: &App) -> Part<'_> {
    let (p, is_live) = (app.palette(), app.view == View::Running);
    let content = match app.view {
        View::Running if app.is_small => small_bar(app),
        View::Running => live_bar(app),
        _ => main_panel(app),
    };
    let width = if is_live && app.is_small { SMALL_WIDTH } else { FULL_WIDTH };
    let framed = container(content).width(width).padding(1).style(move |_| frame_style(p, is_live));
    // Inside a scroll area the content gets the size it wants, and the window follows it.
    let measured = sensor(framed).key((app.view, app.is_small)).on_show(Message::Fit).on_resize(Message::Fit);
    let hidden = Direction::Both { vertical: Scrollbar::hidden(), horizontal: Scrollbar::hidden() };
    scrollable(measured).direction(hidden).width(Fill).height(Fill).into()
}

fn main_panel(app: &App) -> Part<'_> {
    let mut body = column![container(logo(app, 74.0)).padding(Padding { top: 2.0, bottom: 16.0, ..Padding::ZERO })].width(Fill).align_x(Center);
    if !app.server.is_empty() {
        let p = app.palette();
        body = body.push(column![
            text(texts::help_from()).size(14).color(p.text_dim),
            text(&app.server).size(18).font(SEMIBOLD).color(p.accent_text).align_x(Center),
            space().height(18),
        ].align_x(Center));
    }
    let body = body.push(match app.view {
        View::Connecting | View::Ready => number_panel(app),
        View::Asking => ask_panel(app),
        View::Crashed => crash_panel(app),
        _ => message_panel(app),
    });
    column![header(app), container(body).padding(Padding { top: 14.0, right: 30.0, bottom: 26.0, left: 30.0 })].into()
}

fn header(app: &App) -> Part<'_> {
    let p = app.palette();
    let name = rich_text![span("Self").color(p.wordmark), span("Remote").color(p.accent_text)].font(WORDMARK).size(14).on_link_click(iced::never);
    let left = row![logo(app, 22.0), name, text(texts::VERSION).size(12).color(p.text_dim)].spacing(9).align_y(Center);
    let frame = |drawing, message| pressable(app, container(icon(drawing, 16.0, p.text_dim)).center(Fill), Look::Frame, message).padding(0).width(44).height(44);
    let bar = row![container(left).padding(Padding::ZERO.left(14)).width(Fill), frame(icons::MINIMIZE, Message::Minimize), frame(icons::CLOSE, Message::Close)]
        .height(44).align_y(Center);
    draggable(mouse_area(bar)).into()
}

fn logo(app: &App, size: f32) -> image::Image<image::Handle> {
    image(app.logo.clone()).width(size).height(size).filter_method(image::FilterMethod::Linear)
}

fn title<'a>(app: &App, content: &'a str) -> Part<'a> {
    text(content).size(26).font(SEMIBOLD).color(app.palette().text).width(Fill).align_x(Center).into()
}

fn body_text<'a>(app: &App, content: &'a str) -> Part<'a> {
    text(content).size(15).line_height(LineHeight::Absolute(Pixels(22.0))).color(app.palette().text_dim).width(Fill).align_x(Center).into()
}

fn number_panel(app: &App) -> Part<'_> {
    let p = app.palette();
    let is_ready = app.view == View::Ready && app.number.len() == DIGITS;
    let digits = |i: usize| {
        let part = if is_ready { app.number.get(i * 3..i * 3 + 3).unwrap_or(NO_DIGITS) } else { NO_DIGITS };
        text(part).font(MONO_MEDIUM).size(39).color(p.text).width(Fill).align_x(Center)
    };
    let tiles = stack![icons::number_tiles(p), row![digits(0), digits(1), digits(2)].height(88).align_y(Center)].height(88);
    let copy = row![icon(icons::COPY, 20.0, p.text), text(if app.is_copied { texts::copied() } else { texts::copy_number() })].spacing(8).align_y(Center);
    let copy = pressable_maybe(app, container(copy).center_x(Fill).center_y(Fill), Look::Plain, Message::Copy, is_ready).width(Fill).height(52);
    let state = row![
        container(icons::dot(if is_ready { p.online } else { p.neutral })).padding(Padding::ZERO.top(6)),
        text(if is_ready { texts::ready() } else { texts::fetching_number() }).size(14).line_height(LineHeight::Absolute(Pixels(21.0))).color(p.text_dim).width(Fill),
    ].spacing(10);
    column![
        title(app, texts::your_number()), space().height(20), tiles, space().height(18),
        text(texts::trust()).size(15).font(SEMIBOLD).width(Fill).align_x(Center), space().height(4),
        text(texts::trust_text()).size(13).color(p.text_dim).width(Fill).align_x(Center),
        space().height(20), copy, space().height(20), divider(p), space().height(16), state, space().height(18), log_part(app),
    ].into()
}

fn ask_panel(app: &App) -> Part<'_> {
    let p = app.palette();
    let choice = |drawing, name: &'static str, note: &'static str, control: bool| {
        let is_chosen = app.wants_control == control;
        let content = row![
            icon(drawing, 22.0, if is_chosen { p.accent_text } else { p.text_dim }),
            column![text(name).color(p.text).size(15), text(note).color(p.text_dim).size(13)].width(Fill),
        ].spacing(12).align_y(Center);
        pressable(app, content, Look::Choice { is_chosen }, Message::Choose { control }).padding([12, 14]).width(Fill)
    };
    column![
        title(app, texts::ask_title()), space().height(6), body_text(app, texts::ask_text()), space().height(20),
        choice(icons::MOUSE, texts::control(), texts::control_text(), true), space().height(8),
        choice(icons::EYE, texts::view_only(), texts::view_only_text(), false), space().height(20),
        no_or_yes(app, Message::Answer(false), Message::Answer(true)),
    ].into()
}

fn no_or_yes(app: &App, no: Message, yes: Message) -> Part<'_> {
    row![big(app, texts::decline(), Look::Plain, no), big(app, texts::allow(), Look::Main, yes)].spacing(10).into()
}

fn big<'a>(app: &App, name: &'a str, look: Look, message: Message) -> button::Button<'a, Message> {
    pressable(app, container(text(name).size(17).font(SEMIBOLD)).center(Fill), look, message).width(Fill).height(52)
}

fn crash_panel(app: &App) -> Part<'_> {
    column![
        title(app, texts::crashed()), space().height(6), body_text(app, texts::crashed_text()), space().height(20),
        big(app, texts::save_log(), Look::Main, Message::SaveLog), space().height(10), log_result(app), space().height(10),
        big(app, texts::close(), Look::Plain, Message::Close),
    ].into()
}

fn message_panel(app: &App) -> Part<'_> {
    let p = app.palette();
    let (name, content, action) = match app.view {
        View::Ended => (texts::ended(), texts::ended_text(), texts::new_number()),
        View::Declined => (texts::declined(), texts::ended_text(), texts::new_number()),
        View::Refused => (texts::refused(), texts::refused_text(), texts::try_again()),
        View::NoServer => (texts::no_server_title(), texts::no_server(), texts::close()),
        View::Failed => (texts::failed_title(), texts::start_failed(), texts::close()),
        _ => (texts::offline(), texts::offline_text(), texts::try_again()),
    };
    let message = if matches!(app.view, View::NoServer | View::Failed) { Message::Close } else { Message::Restart };
    let look = if matches!(app.view, View::Ended | View::Declined) { Look::Main } else { Look::Plain };
    let mut all = column![title(app, name), space().height(6), body_text(app, content), space().height(20), big(app, action, look, message), space().height(14), log_part(app)].align_x(Center);
    if app.view == View::Ended {
        // Only after a session, never during one.
        let link = pressable(app, text(texts::coffee()).size(13), Look::Link, Message::Coffee).padding([2, 6]);
        all = all.push(space().height(18)).push(text(texts::free()).size(13).color(p.text_dim)).push(link);
    }
    all.into()
}

fn elapsed(app: &App, size: f32) -> Part<'_> {
    let p = app.palette();
    let seconds = app.elapsed.as_secs();
    let color = if app.status.interrupted { p.text_dim.scale_alpha(0.45) } else { p.text_dim };
    text(format!("{:02}:{:02}", seconds / 60, seconds % 60)).font(MONO).size(size).color(color).into()
}

fn grip<'a>(p: Palette, size: f32) -> Part<'a> {
    icon(icons::GRIP, size, p.text_dim).into()
}

fn live_bar(app: &App) -> Part<'_> {
    let p = app.palette();
    let name = if app.status.interrupted { texts::interrupted() } else { texts::running() };
    let end = pressable(app, container(text(texts::end()).size(15).font(SEMIBOLD)).center_y(Fill), Look::End, Message::End).padding([0, 18]).height(42);
    let fold = pressable(app, container(icon(icons::FOLD, 20.0, p.text_dim)).center(Fill), Look::Frame, Message::Fold(true)).padding(0).width(44).height(44);
    let head = row![
        grip(p, 22.0), space().width(6), logo(app, 34.0), space().width(12),
        column![text(name).size(17).font(SEMIBOLD), elapsed(app, 15.0)].width(Fill), end, space().width(6), fold,
    ].align_y(Center).padding(Padding { top: 14.0, right: 8.0, bottom: 14.0, left: 8.0 });
    let head = draggable(mouse_area(head)).interaction(mouse::Interaction::Move);
    let rest = match app.status.question {
        Some(tool) => question(app, tool),
        None => switches(app),
    };
    column![head, divider(p), container(rest).padding([12, 16]).width(Fill)].into()
}

/// The core blocks mouse and keyboard from afar while this is open.
fn question(app: &App, tool: Tool) -> Part<'_> {
    let (name, content) = match tool {
        Tool::Files => (texts::ask_files(), texts::ask_files_text()),
        Tool::Terminal => (texts::ask_terminal(), texts::ask_terminal_text()),
        Tool::Info => (texts::ask_info(), texts::ask_info_text()),
    };
    column![
        space().height(4), text(name).size(19).font(SEMIBOLD), space().height(6),
        text(content).size(14).line_height(LineHeight::Absolute(Pixels(21.0))).color(app.palette().text_dim),
        space().height(16), no_or_yes(app, Message::AnswerTool(false), Message::AnswerTool(true)), space().height(4),
    ].into()
}

fn switches(app: &App) -> Part<'_> {
    let p = app.palette();
    let note = |content: &'static str, color: Color| text(content).size(14).color(color).width(Fill);
    let mut all = column![].spacing(12);
    if app.status.interrupted {
        all = all.push(note(texts::interrupted_text(), p.text));
    }
    match app.shown.screen {
        ScreenState::Fine => {}
        ScreenState::Asking => all = all.push(note(texts::screen_asking(), p.accent_text)),
        ScreenState::Missing => {
            let again = pressable(app, text(texts::screen_again()).size(14).font(SEMIBOLD), Look::Plain, Message::ShowScreen).padding([6, 12]);
            all = all.push(note(texts::screen_missing(), p.text)).push(again);
        }
    }
    all = all.push(switch(app, texts::share_input(), app.status.control, Message::SetControl));
    if app.shown.is_watch_only && !app.status.control {
        all = all.push(note(texts::screen_only(), p.text_dim));
    }
    all = all.push(switch(app, texts::microphone(), app.voice == VoiceState::On, Message::SetMicrophone));
    let voice = match app.voice {
        VoiceState::Quiet => None,
        VoiceState::On => Some(texts::microphone_on()),
        VoiceState::Missing => Some(texts::microphone_missing()),
        VoiceState::SpokenTo => Some(texts::somebody_talks()),
    };
    if let Some(voice) = voice {
        all = all.push(note(voice, p.accent_text));
    }
    if app.status.files_allowed {
        all = all.push(permission(app, icons::FILE, if app.status.files_open { texts::files_open() } else { texts::files_allowed() }, Tool::Files));
    }
    if app.status.terminal_allowed {
        all = all.push(permission(app, icons::TERMINAL, if app.status.terminal_open { texts::terminal_open() } else { texts::terminal_allowed() }, Tool::Terminal));
    }
    if app.status.info_allowed {
        all = all.push(permission(app, icons::INFO, texts::info_allowed(), Tool::Info));
    }
    if app.talk.is_open {
        return all.push(chat::panel(app)).push(log_part(app)).into();
    }
    all.push(container(chat::button(app)).center_x(Fill)).push(log_part(app)).into()
}

/// Works without a session and without a server.
fn log_part(app: &App) -> Part<'_> {
    let p = app.palette();
    let name = row![icon(icons::FILE, 18.0, p.text), text(texts::save_log()).size(14).font(SEMIBOLD)].spacing(8).align_y(Center);
    let save = pressable_maybe(app, name, Look::Plain, Message::SaveLog, app.saving != Saving::Asking).padding([6, 12]);
    column![save, log_result(app)].spacing(if app.saving > Saving::Asking { 8 } else { 0 }).width(Fill).align_x(Center).into()
}

fn log_result(app: &App) -> Part<'_> {
    let note = |content: &'static str| text(content).size(13).color(app.palette().text_dim).width(Fill).align_x(Center);
    match app.saving {
        Saving::Idle | Saving::Asking => space().into(),
        Saving::Saved => note(texts::log_saved()).into(),
        Saving::InDownloads => column![note(texts::log_saved()), note(texts::log_in_downloads())].spacing(4).into(),
        Saving::InHome => column![note(texts::log_saved()), note(texts::log_in_home())].spacing(4).into(),
        Saving::Failed => note(texts::log_failed()).into(),
    }
}

fn switch<'a>(app: &App, name: &'a str, is_on: bool, message: fn(bool) -> Message) -> Part<'a> {
    let (p, has_focus) = (app.palette(), app.focus.as_ref() == Some(&message(!is_on)));
    let knob = toggler(is_on).size(24).on_toggle(message).style(move |_, status| switch_style(p, status));
    let knob = container(knob).padding(2).style(move |_| container::Style {
        border: iced::Border { color: if has_focus { p.accent } else { Color::TRANSPARENT }, width: 2.0, radius: 14.0.into() }, ..Default::default()
    });
    row![text(name).size(14).width(Fill), knob].align_y(Center).into()
}

fn permission<'a>(app: &App, drawing: &str, name: &'a str, tool: Tool) -> Part<'a> {
    let block = pressable(app, text(texts::block()).size(14).font(SEMIBOLD), Look::Plain, Message::Block(tool)).padding([6, 12]);
    row![icon(drawing, 20.0, app.palette().text), text(name).size(14).width(Fill), block].spacing(10).align_y(Center).into()
}

/// The session bar made small. It never disappears: the person must see that someone is connected.
fn small_bar(app: &App) -> Part<'_> {
    let p = app.palette();
    let mut bar = row![grip(p, 20.0), space().width(4), logo(app, 22.0), space().width(8), container(elapsed(app, 14.0)).width(Fill)].align_y(Center);
    let signs = [
        (app.status.files_allowed, icons::FILE, p.text, texts::files_allowed()),
        (app.status.terminal_allowed, icons::TERMINAL, p.text, texts::terminal_allowed()),
        (app.status.info_allowed, icons::INFO, p.text, texts::info_allowed()),
        (app.voice == VoiceState::On, icons::MIC, p.accent_text, texts::microphone_on()),
    ];
    for (_, drawing, color, note) in signs.into_iter().filter(|s| s.0) {
        bar = bar.push(tooltip(icon(drawing, 18.0, color), text(note).size(12), tooltip::Position::Left)).push(space().width(6));
    }
    let unfold = pressable(app, container(icon(icons::UNFOLD, 18.0, p.text_dim)).center(Fill), Look::Frame, Message::Fold(false)).padding(0).width(36).height(36);
    let bar = bar.push(unfold).padding(Padding::ZERO.left(6)).width(Fill).height(Shrink);
    draggable(mouse_area(bar)).interaction(mouse::Interaction::Move).into()
}

/// Moves the window once the pointer moves. A short click would leave it hanging on the pointer.
fn draggable(area: MouseArea<'_, Message>) -> MouseArea<'_, Message> {
    area.on_press(Message::Grip(true)).on_release(Message::Grip(false)).on_exit(Message::Grip(false)).on_move(|_| Message::Drag)
}

fn divider<'a>(p: Palette) -> Part<'a> {
    container(space().height(1)).width(Fill).style(move |_| container::Style { background: Some(p.divider.into()), ..Default::default() }).into()
}

fn pressable<'a>(app: &App, content: impl Into<Part<'a>>, look: Look, message: Message) -> button::Button<'a, Message> {
    pressable_maybe(app, content, look, message, true)
}

pub fn pressable_maybe<'a>(app: &App, content: impl Into<Part<'a>>, look: Look, message: Message, is_active: bool) -> button::Button<'a, Message> {
    let (p, has_focus) = (app.palette(), app.focus.as_ref() == Some(&message));
    button(content.into()).on_press_maybe(is_active.then_some(message)).style(move |_, status| button_style(p, look, has_focus, status))
}


#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_easy_to_read_out() {
        assert_eq!(super::spaced("123456789"), "123 456 789");
    }
}
