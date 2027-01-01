//! Everything before and after a session.
use iced::widget::{column, container, image, rich_text, row, scrollable, space, span, text};
use iced::{Center, Fill, Padding};

use super::assist::Act;
use super::icons::{self, icon};
use super::parts::{big, body, card, divider, field, icon_button, log_part, pressable, title, typed_path, warning, Part, CHECK, PLUS, TRASH};
use super::style::{Look, MONO, SEMIBOLD, WORDMARK};
use super::{App, Message, Page, NEW_NUMBER_FIELD, NUMBER_FIELD};
use crate::desk::Purpose;
use crate::logic::book::{self, Device};
use crate::session::Stage;
use crate::texts;

const WIDTH: f32 = 500.0;

pub fn view(app: &App) -> Part<'_> {
    let mut all = column![].width(Fill).align_x(Center);
    if app.page != Page::Home { all = all.push(container(logo(app, 74.0)).padding(Padding::ZERO.bottom(16))); }
    let page = match &app.page {
        Page::NoServer => message(app, texts::no_server_title(), texts::no_server()),
        Page::NoStorage => message(app, texts::storage_title(), texts::storage()),
        Page::Locked => locked(app),
        Page::Calling | Page::Live => calling(app),
        Page::Home => home(app),
        Page::Result { title, text } => column![
            message(app, title, text), space().height(20),
            row![big(app, texts::back(), Look::Plain, Some(Message::GoHome)), big(app, texts::try_again(), Look::Main, Some(Message::Repeat))].spacing(10),
        ].into(),
    };
    let all = all.push(page).push(space().height(22)).push(log_part(app));
    let inner = container(all).max_width(WIDTH).padding(Padding { top: 18.0, right: 24.0, bottom: 26.0, left: 24.0 });
    column![header(app), scrollable(container(inner).center_x(Fill)).height(Fill)].into()
}

fn logo(app: &App, size: f32) -> image::Image<image::Handle> {
    image(app.logo.clone()).width(size).height(size).filter_method(image::FilterMethod::Linear)
}

fn header(app: &App) -> Part<'_> {
    let p = app.palette();
    let name = rich_text![span("Self").color(p.wordmark), span("Remote").color(p.accent_text)].font(WORDMARK).size(15).on_link_click(iced::never);
    let bar = row![logo(app, 24.0), name, text(format!("Admin {}", texts::VERSION)).size(13).color(p.text_dim)].spacing(9).align_y(Center).padding([10, 16]);
    column![bar, divider(p)].into()
}

fn message<'a>(app: &App, name: &'a str, content: &'a str) -> Part<'a> {
    column![title(app, name), space().height(6), body(app, content)].into()
}

/// Before the owner of the server has unlocked this program.
fn locked(app: &App) -> Part<'_> {
    let p = app.palette();
    let steps = [texts::step_copy(), texts::step_unlock(), texts::step_file()].into_iter().zip(1..).fold(column![].spacing(10), |all, (step, number)| {
        all.push(row![text(format!("{number}.")).size(15).font(SEMIBOLD).color(p.accent_text).width(18), text(step).size(15).width(Fill)].spacing(6))
    });
    let copy = row![icon(if app.is_copied { CHECK } else { icons::COPY }, 18.0, p.text), text(if app.is_copied { texts::copied() } else { texts::copy_key() }).size(16).font(SEMIBOLD)];
    let mut all = column![
        title(app, texts::locked_title()), space().height(6), body(app, texts::locked(&app.server)), space().height(20), steps, space().height(18),
        text(texts::device_key()).size(13).color(p.text_dim), space().height(4), text(&app.device_key).size(13).font(MONO).wrapping(text::Wrapping::Glyph), space().height(14),
        pressable(app, container(copy.spacing(8).align_y(Center)).center(Fill), Look::Plain, Some(Message::CopyKey)).padding(0).width(Fill).height(46), space().height(10),
        big(app, texts::choose_file(), Look::Main, Some(Message::Choose(Purpose::Key))),
    ];
    if let Some(typed) = typed_path(app, |purpose| purpose == Purpose::Key) { all = all.push(space().height(14)).push(typed); }
    if let Some(note) = app.key_note { all = all.push(space().height(14)).push(warning(app, note)); }
    all.into()
}

fn home(app: &App) -> Part<'_> {
    let p = app.palette();
    let is_ready = book::is_complete(&app.number);
    let number = field(app, "123 456 789", &app.number, true, 22.0, Message::Number).id(NUMBER_FIELD).on_submit_maybe(is_ready.then_some(Message::Connect));
    let add = if app.is_adding { icon_button(app, icons::CLOSE, texts::cancel(), Message::Add(false)) } else { icon_button(app, PLUS, texts::add_computer(), Message::Add(true)) };
    let mut all = column![
        text(texts::connect_title()).size(24).font(SEMIBOLD), space().height(4), text(texts::connect_text()).size(15).color(p.text_dim), space().height(16),
        row![number, big(app, texts::connect(), Look::Main, is_ready.then_some(Message::Connect)).width(140).height(50)].spacing(10).align_y(Center),
        space().height(22), divider(p), space().height(18),
        row![text(texts::my_computers()).size(18).font(SEMIBOLD).width(Fill), add].align_y(Center), space().height(8),
    ].width(Fill);
    if app.is_adding {
        let can_save = book::is_complete(&app.new_number) && !app.new_name.trim().is_empty();
        all = all.push(field(app, texts::name(), &app.new_name, false, 15.0, Message::NewName)).push(space().height(8)).push(row![
            field(app, texts::number(), &app.new_number, true, 15.0, Message::NewNumber).id(NEW_NUMBER_FIELD).on_submit_maybe(can_save.then_some(Message::SaveDevice)),
            big(app, texts::save(), Look::Plain, can_save.then_some(Message::SaveDevice)).width(130).height(42),
        ].spacing(8).align_y(Center)).push(space().height(12));
    }
    if let Some(notice) = app.helping.notice() {
        let words = container(text(notice).size(14)).padding(12).width(Fill).style(move |_| card(p.control, p.accent, 8.0));
        all = all.push(words).push(space().height(8));
    }
    if let Some(note) = app.book_note { all = all.push(warning(app, note)).push(space().height(8)); }
    let devices = app.book.as_ref().map_or(&[][..], |b| b.devices());
    if devices.is_empty() {
        all.push(text(texts::no_computers()).size(14).color(p.text_dim)).into()
    } else {
        all.push(devices.iter().fold(column![].spacing(6), |list, d| list.push(device(app, d)))).into()
    }
}

fn device<'a>(app: &App, device: &'a Device) -> Part<'a> {
    let p = app.palette();
    let is_online = app.online.as_ref().map(|o| o.contains(&device.id));
    let words = column![text(&device.name).size(15).font(SEMIBOLD).color(p.text), text(book::shown(&device.number)).size(12).font(MONO).color(p.text_dim)].spacing(1).width(Fill);
    let state = is_online.map_or("", |on| if on { texts::online() } else { texts::offline() });
    let face = row![icons::dot(if is_online == Some(true) { p.online } else { p.neutral }), words, text(state).size(13).color(p.text_dim)].spacing(12).align_y(Center);
    let call = pressable(app, face, Look::Frame, Some(Message::Call { number: device.number.clone(), name: device.name.clone() })).padding([8, 12]).width(Fill);
    let remove = icon_button(app, TRASH, format!("{}: {}", texts::remove(), device.name), Message::RemoveDevice(device.id.clone()));
    let mut all = row![call].spacing(4).align_y(Center);
    if is_online == Some(false) && !device.macs.is_empty() {
        all = all.push(pressable(app, text(texts::wake()).size(13).font(SEMIBOLD), Look::Plain, Some(Message::Assist(Act::Wake(device.id.clone())))).padding([7, 12]));
    }
    container(all.push(remove)).padding(Padding::ZERO.right(6)).width(Fill).style(move |_| card(p.control, p.divider, 8.0)).into()
}

fn calling(app: &App) -> Part<'_> {
    let (words, more) = match app.session.as_ref().map(|s| s.stage) {
        Some(Stage::Waiting) => (texts::waiting(), texts::waiting_text()),
        Some(Stage::Returning) => (texts::restarting_title(), texts::restarting()),
        _ => (texts::dialing(), ""),
    };
    let name = text(&app.call_name).size(18).font(SEMIBOLD).color(app.palette().accent_text);
    let mut all = column![title(app, words), space().height(6), name].align_x(Center);
    if !more.is_empty() { all = all.push(space().height(6)).push(body(app, more)); }
    all.push(space().height(20)).push(big(app, texts::cancel(), Look::Plain, Some(Message::End))).into()
}
