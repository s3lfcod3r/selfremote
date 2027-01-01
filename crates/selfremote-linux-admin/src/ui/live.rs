//! The screen of the other computer with everything around it.
use iced::widget::text::LineHeight;
use iced::widget::{canvas, column, container, progress_bar, row, scrollable, sensor, space, stack, text};
use iced::{Border, Center, Color, Fill, Pixels, Shrink};

use super::console::Console;
use super::icons::{self, icon};
use super::parts::{big, card, divider, icon_button, note, pressable, typed_path, warn, warning, Part, BACK, FOLDER, FULL, KEYBOARD, SAVE, SPEAKER};
use super::screen::Remote;
use super::style::{Look, MONO, SEMIBOLD};
use super::{assist, chat, App, Keyboard, Message};
use crate::desk::Purpose;
use crate::files::{Job, Note as FilesNote, View};
use crate::logic::event::Way;
use crate::logic::files::shown;
use crate::logic::keyplan::Special;
use crate::logic::picture::Quality;
use crate::save::Saving;
use crate::session::{Session, Stage};
use crate::terminal::Note as ConsoleNote;
use crate::{system, texts};

const FILES_WIDTH: f32 = 350.0;
const CHAT_WIDTH: f32 = 320.0;
const CONSOLE_HEIGHT: f32 = 280.0;

pub fn view<'a>(app: &'a App, session: &'a Session) -> Part<'a> {
    let p = app.palette();
    let files = session.files.view();
    let mut all = column![bar(app, session, files.is_open), divider(p)];
    if app.has_keys_pane { all = all.push(keys(app, session)).push(divider(p)); }
    if let Some(strip) = assist::strip(app, session) { all = all.push(strip).push(divider(p)); }
    if session.stage == Stage::Open && !session.can_control { all = all.push(container(warning(app, texts::view_only(session.system))).padding(10)); }
    let mut left = column![picture(app, session)].width(Fill);
    if session.terminal.is_open { left = left.push(divider(p)).push(console(app, session)); }
    let mut middle = row![left].height(Fill);
    let line = || container(space().width(1)).height(Fill).style(move |_| container::Style { background: Some(p.divider.into()), ..Default::default() });
    if app.helping.talk.is_open { middle = middle.push(line()).push(container(chat::pane(app, session)).width(CHAT_WIDTH)); }
    if files.is_open { middle = middle.push(line()).push(container(files_pane(app, files)).width(FILES_WIDTH)); }
    all.push(middle).push(divider(p)).push(status(app, session)).into()
}

fn bar<'a>(app: &'a App, session: &Session, has_files: bool) -> Part<'a> {
    let p = app.palette();
    let entry = |drawing: &str, name: &'static str, is_on: bool, message: Message| {
        let color = if is_on { p.accent_text } else { p.text };
        let face = row![icon(drawing, 18.0, color), text(name).size(14).color(color).wrapping(text::Wrapping::None)].spacing(7).align_y(Center);
        pressable(app, face, if is_on { Look::Choice { is_chosen: true } } else { Look::Frame }, Some(message)).padding([8, 10])
    };
    let mut left = row![
        entry(SPEAKER, texts::sound(), session.has_sound, Message::Sound(!session.has_sound)),
        entry(FOLDER, texts::files(), has_files, Message::FilesPane(!has_files)),
    ].spacing(4).align_y(Center);
    if session.system.has_terminal() {
        left = left.push(entry(icons::TERMINAL, texts::terminal(), session.terminal.is_open, Message::ConsolePane(!session.terminal.is_open)));
    }
    left = left
        .push(entry(KEYBOARD, texts::keys(), app.has_keys_pane, Message::KeysPane(!app.has_keys_pane)))
        .push(entry(FULL, texts::full_screen(), app.is_full_screen, Message::FullScreen(!app.is_full_screen)));
    for (drawing, name, is_on, act, has_news) in assist::entries(app, session) {
        let button = entry(drawing, name, is_on, Message::Assist(act));
        left = if has_news { left.push(row![button, icons::dot(p.accent)].align_y(Center)) } else { left.push(button) };
    }
    let left = container(left.wrap());
    let end = pressable(app, text(texts::disconnect()).size(15).font(SEMIBOLD), Look::End, Some(Message::End)).padding([8, 16]);
    row![left.width(Fill), icon_button(app, SAVE, texts::save_log(), Message::SaveLog), end].spacing(8).align_y(Center).padding([8, 10]).into()
}

/// Keys this computer keeps for itself, and how good the picture is.
fn keys<'a>(app: &'a App, session: &Session) -> Part<'a> {
    let choice = |name: String, is_chosen: bool, message: Message| pressable(app, text(name).size(13), Look::Choice { is_chosen }, Some(message)).padding([6, 10]);
    let quality = Quality::ALL.into_iter().fold(row![text(texts::quality()).size(13).color(app.palette().text_dim)].spacing(6).align_y(Center), |all, q| {
        all.push(choice(texts::quality_name(q), session.quality == q, Message::Quality(q)))
    });
    let mut all = column![].spacing(8);
    let special = Special::all_for(session.system);
    if !special.is_empty() {
        all = all.push(special.iter().fold(row![].spacing(6), |line, key| line.push(choice(texts::special(*key), false, Message::Press(*key)))).wrap());
    }
    container(all.push(quality.wrap())).padding([10, 12]).width(Fill).into()
}

fn picture<'a>(app: &'a App, session: &'a Session) -> Part<'a> {
    let remote = Remote {
        shown: app.shown.as_ref(), control: (session.stage == Stage::Open).then_some(&*session.control), system: session.system, cursor: &session.cursor,
        has_keyboard: app.keyboard == Keyboard::Screen && app.is_focused && app.typed.is_none(), is_drawing: app.helping.is_drawing,
    };
    let screen = sensor(canvas(remote).width(Fill).height(Fill)).on_show(Message::ScreenSize).on_resize(Message::ScreenSize);
    let cover = if session.stage == Stage::Resuming { Some(texts::resuming()) } else if !session.has_picture { Some(texts::waiting_for_picture()) } else { None };
    let p = app.palette();
    let cover = cover.map(|words| {
        let words = container(text(words).size(15).font(SEMIBOLD).color(p.text)).padding([14, 20]).style(move |_| card(p.card, p.control_border, 8.0));
        container(words).center(Fill)
    });
    let mut all = stack![screen];
    if let Some(cover) = cover { all = all.push(cover); }
    if let Some(notice) = assist::notice(app) { all = all.push(notice); }
    container(all).width(Fill).height(Fill)
        .style(|_| container::Style { background: Some(Color::BLACK.into()), ..Default::default() }).into()
}

fn console<'a>(app: &'a App, session: &'a Session) -> Part<'a> {
    let note = match session.terminal.note {
        ConsoleNote::None => None,
        ConsoleNote::Loading => Some(note(app, texts::loading(), None)),
        ConsoleNote::Asking => Some(note(app, texts::terminal_asking(), None)),
        ConsoleNote::Denied => Some(note(app, texts::terminal_denied(), Some((texts::ask_again(), Message::RestartConsole)))),
        ConsoleNote::Ended => Some(note(app, texts::terminal_ended(), Some((texts::open_again(), Message::RestartConsole)))),
        ConsoleNote::Lost => Some(note(app, texts::interrupted(), Some((texts::open_again(), Message::RestartConsole)))),
    };
    let has_keyboard = app.keyboard == Keyboard::Console && app.is_focused && app.typed.is_none();
    let inner = match note {
        Some(note) => note,
        None => {
            let screen = canvas(Console { terminal: &session.terminal, palette: app.palette(), is_dark: app.is_dark, has_keyboard }).width(Fill).height(Fill);
            sensor(screen).on_show(Message::ConsoleSize).on_resize(Message::ConsoleSize).into()
        }
    };
    container(inner).width(Fill).height(CONSOLE_HEIGHT).into()
}

fn status<'a>(app: &'a App, session: &Session) -> Part<'a> {
    let p = app.palette();
    let is_good = session.stage == Stage::Open && !session.is_quiet;
    let state = match (session.stage, session.is_quiet, session.way) {
        (Stage::Resuming, ..) => texts::resuming(),
        (_, true, _) => texts::quiet(),
        (_, _, Some(Way::Relay)) => texts::relay(),
        (_, _, Some(_)) => texts::direct(),
        _ => texts::dialing(),
    };
    let mut line = row![row![icons::dot(if is_good { p.online } else { warn(app).line }), text(state).size(13).color(p.text_dim)].spacing(8).align_y(Center)].spacing(18).align_y(Center);
    if session.stage == Stage::Open && session.has_picture {
        let (width, height) = session.picture_size;
        for number in [texts::fps(session.numbers.fps), format!("{width} × {height}"), format!("{} ms", session.numbers.rtt)] {
            line = line.push(text(number).size(12).font(MONO).color(p.text_dim));
        }
    }
    let saved = match app.saving { Saving::Idle | Saving::Asking => "", Saving::Failed => texts::log_failed(), Saving::Saved => texts::log_saved_short(), Saving::InDownloads => texts::log_in_downloads(), Saving::InHome => texts::log_in_home() };
    container(line.push(space().width(Fill)).push(text(saved).size(13).color(p.text_dim))).padding([7, 16]).into()
}

fn files_pane(app: &App, view: View) -> Part<'_> {
    let p = app.palette();
    let name = view.folder.as_ref().map_or_else(|| texts::files().to_string(), |f| shown(f.path.as_deref().unwrap_or("")));
    let mut head = row![].spacing(4).align_y(Center).padding(6);
    if view.folder.is_some() { head = head.push(icon_button(app, BACK, texts::back(), Message::FilesBack)); }
    let head = head.push(space().width(4)).push(text(name).size(14).font(SEMIBOLD).width(Fill)).push(icon_button(app, icons::CLOSE, texts::close(), Message::FilesPane(false)));
    let again = || Message::AskFiles;
    let content = match view.note {
        FilesNote::Loading => note(app, texts::loading(), None),
        FilesNote::Asking => note(app, texts::files_asking(), None),
        FilesNote::Denied => note(app, texts::files_denied(), Some((texts::ask_again(), again()))),
        FilesNote::Lost => note(app, texts::interrupted(), Some((texts::open_again(), again()))),
        FilesNote::NotShared => note(app, texts::not_shared(), Some((texts::back(), Message::FilesBack))),
        FilesNote::None if view.folder.is_some() && view.entries().is_empty() => note(app, texts::empty_folder(), None),
        FilesNote::None => entries(app, &view),
    };
    let mut all = column![head, divider(p), container(content).height(Fill)];
    if !view.jobs.is_empty() || view.outcome.is_some() { all = all.push(progress(app, &view)); }
    if let Some(typed) = typed_path(app, |purpose| purpose != Purpose::Key) {
        all = all.push(container(typed).padding(12));
    } else if view.folder.is_some() && view.note == FilesNote::None {
        let fetch = big(app, texts::fetch(), Look::Main, (!view.chosen.is_empty()).then_some(Message::Choose(Purpose::Fetch)));
        let send = row![
            big(app, texts::send_files(), Look::Plain, Some(Message::Choose(Purpose::SendFiles))), big(app, texts::send_folder(), Look::Plain, Some(Message::Choose(Purpose::SendFolder))),
        ].spacing(8);
        let mut actions = column![fetch, send].spacing(8).padding(12).align_x(Center);
        // Under Wayland the window layer does not take anything that is dragged here.
        if !system::is_wayland() { actions = actions.push(text(texts::drop_hint()).size(12).color(p.text_dim)); }
        all = all.push(actions);
    }
    all.into()
}

fn entries<'a>(app: &App, view: &View) -> Part<'a> {
    let list = column![].spacing(2).padding(8);
    let list = if view.folder.is_none() {
        view.places.iter().fold(list, |all, place| all.push(line(app, true, texts::place(place), None, false, Message::Show(place.path.clone()))))
    } else {
        view.entries().iter().fold(list, |all, entry| {
            let press = Message::Pick { path: entry.path.clone(), is_folder: entry.is_dir };
            all.push(line(app, entry.is_dir, entry.name.clone(), (!entry.is_dir).then_some(entry.size), view.chosen.contains(&entry.path), press))
        })
    };
    scrollable(list).height(Fill).width(Fill).into()
}

fn line<'a>(app: &App, is_folder: bool, name: String, size: Option<u64>, is_chosen: bool, press: Message) -> Part<'a> {
    let p = app.palette();
    let words = text(name).size(14).color(p.text).width(Fill).line_height(LineHeight::Absolute(Pixels(19.0)));
    let mut face = row![icon(if is_folder { FOLDER } else { icons::FILE }, 18.0, if is_folder { p.accent_text } else { p.text_dim }), words].spacing(10).align_y(Center);
    if let Some(size) = size { face = face.push(text(texts::size(size)).size(12).color(p.text_dim)); }
    let look = if is_chosen { Look::Choice { is_chosen: true } } else { Look::Frame };
    pressable(app, face, look, Some(press)).padding([7, 10]).width(Fill).into()
}

fn progress<'a>(app: &App, view: &View) -> Part<'a> {
    let p = app.palette();
    let mut all = view.jobs.iter().fold(column![].spacing(8), |all, job| all.push(job_line(app, job)));
    if let Some(outcome) = view.outcome { all = all.push(text(texts::outcome(outcome)).size(13).color(p.text_dim)); }
    container(all).padding(12).width(Fill).style(move |_| container::Style { background: Some(p.control.into()), ..Default::default() }).into()
}

fn job_line<'a>(app: &App, job: &Job) -> Part<'a> {
    let p = app.palette();
    let part = if job.total > 0 { (job.done as f64 / job.total as f64) as f32 } else { 0.0 };
    let bar = progress_bar(0.0..=1.0, part).girth(5).style(move |_| progress_bar::Style {
        background: p.control_border.into(), bar: p.accent.into(), border: Border { radius: 3.0.into(), ..Default::default() },
    });
    row![column![text(job.name.clone()).size(13).color(p.text), bar].spacing(4).width(Fill).height(Shrink), icon_button(app, icons::CLOSE, texts::cancel(), Message::CancelJob(job.id.clone()))]
        .spacing(6).align_y(Center).into()
}
