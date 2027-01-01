//! Choice of the screen, drawing, questions to the other person, the picture as a file and waking up.
use std::time::{Duration, Instant};

use iced::widget::{column, container, row, text};
use iced::{Center, Fill, Shrink, Task, Top};
use selfremote_core::assist::{Outcome, Screen, What};

use super::chat::Talk;
use super::parts::{card, pressable, warning, Part};
use super::style::{Look, SEMIBOLD};
use super::{facts, icons, Answer, App, Keyboard, Message, Page};
use crate::logic::assist::{Host, Note};
use crate::save::Saving;
use crate::session::{Session, Stage};
use crate::texts;

pub const PEN: &str = "M4,20L5,15L16,4L20,8L9,19Z M13,7L17,11";
pub const MORE: &str = "M5,12H5.01 M12,12H12.01 M19,12H19.01";
pub const MONITOR: &str = "M4,5H20V16H4Z M9,20H15 M12,16V20";

const NOTICE_TIME: Duration = Duration::from_secs(8);

#[derive(Clone, Debug)]
pub enum Act {
    Panel(Option<Panel>),
    Screen(u32),
    Draw(bool),
    Wipe,
    Chat(bool),
    /// The chat has the keyboard, or not any more.
    ChatField(bool),
    Clicked,
    Write(String),
    Send,
    Ask(What),
    Photo,
    /// The id of a computer in the book.
    Wake(String),
}

/// Folds out below the buttons, one at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel { Screens, More, Restart, Facts }

#[derive(Default)]
pub struct Helping {
    pub panel: Option<Panel>,
    pub is_drawing: bool,
    pub talk: Talk,
    notice: Option<(&'static str, Instant)>,
    is_saving: bool,
    screen: Option<u32>,
}

impl Helping {
    pub fn notice(&self) -> Option<&'static str> { self.notice.filter(|n| Instant::now() < n.1).map(|n| n.0) }
    fn say(&mut self, words: &'static str) { self.notice = Some((words, Instant::now() + NOTICE_TIME)); }

    pub(super) fn photo_saved(&mut self, saving: Saving) {
        self.is_saving = false;
        match saving {
            Saving::Idle | Saving::Asking => {}
            Saving::Saved => self.say(texts::photo_saved()),
            Saving::InDownloads => self.say(texts::photo_in_downloads()),
            Saving::InHome => self.say(texts::photo_in_home()),
            Saving::Failed => self.say(texts::answer_failed()),
        }
    }
}

impl App {
    pub(super) fn act(&mut self, act: Act) -> Task<Message> {
        match act {
            Act::Panel(panel) => self.fold_out(panel),
            Act::Draw(is_on) => {
                if is_on { self.fold_out(None); self.keyboard = Keyboard::Screen; }
                self.helping.is_drawing = is_on;
            }
            Act::Chat(is_open) => return self.open_chat(is_open),
            Act::ChatField(has_focus) => self.chat_field(has_focus),
            Act::Clicked => return self.look_for_field(),
            Act::Write(text) => self.write(&text),
            Act::Send => self.send_chat(),
            Act::Wake(id) => self.wake_device(&id),
            Act::Screen(_) | Act::Wipe | Act::Ask(_) | Act::Photo => self.act_there(act),
        }
        Task::none()
    }

    /// Ends drawing, because both need the same place.
    fn fold_out(&mut self, panel: Option<Panel>) {
        (self.helping.panel, self.helping.is_drawing) = (panel, false);
        if let Some(session) = &mut self.session { session.assist.facts = None; }
    }

    fn act_there(&mut self, act: Act) {
        if !matches!(act, Act::Wipe) { self.fold_out(None); }
        self.helping.notice = None;
        let Some(session) = &mut self.session else { return };
        match act {
            Act::Screen(id) => session.choose_screen(id),
            Act::Wipe => session.control.wipe(),
            Act::Photo => if !self.helping.is_saving { session.take_photo() },
            Act::Ask(what) => session.ask(what),
            _ => {}
        }
    }

    fn wake_device(&mut self, id: &str) {
        let (Some(core), Some(book)) = (&self.core, &self.book) else { return };
        let Some(device) = book.devices().iter().find(|d| d.id == id) else { return };
        // Every address, not only the first one that works.
        let sent = device.macs.iter().filter(|m| core.wake(m)).count();
        self.helping.say(if sent > 0 { texts::wake_sent() } else { texts::answer_failed() });
    }

    /// Takes over what the other side has told since the last time.
    pub(super) fn follow_session(&mut self) {
        let Some(session) = &mut self.session else { return };
        let host = session.assist.host.as_ref().filter(|_| session.stage == Stage::Open);
        let screen = host.map(|h| h.screen);
        // On another screen nobody wants to draw by accident.
        if !host.is_some_and(|h| h.can_draw) || screen != self.helping.screen { self.helping.is_drawing = false; }
        self.helping.screen = screen;
        if session.assist.facts.is_some() { self.helping.panel = Some(Panel::Facts); }
        if self.helping.talk.is_open { session.assist.saw_chat(); }
        let photo = session.photo();
        let (number, macs) = (session.number.clone(), session.assist.take_macs());
        if let Some(next) = self.book.as_ref().and_then(|b| b.remembering(&number, &macs)) { self.keep(next); }
        let (Some(photo), Some(desk)) = (photo, &self.desk) else { return };
        self.helping.is_saving = true;
        let answers = self.answers.clone();
        desk.save_photo(photo, move |saving| answers.add(Answer::Photo(saving)));
    }
}

/// What stands below the buttons. None for nothing.
pub fn strip<'a>(app: &'a App, session: &'a Session) -> Option<Part<'a>> {
    let host = session.assist.host.as_ref();
    if app.helping.is_drawing { return Some(drawing(app)); }
    match app.helping.panel? {
        Panel::Screens => host.map(|h| screens(app, h)),
        Panel::More => Some(more(app, session)),
        Panel::Restart => host.map(|_| restart(app)),
        Panel::Facts => session.assist.facts.as_ref().map(|f| facts::view(app, f)),
    }
}

fn line<'a>(content: impl Into<Part<'a>>) -> Part<'a> { container(content).padding([10, 12]).width(Fill).into() }

fn choice<'a>(app: &App, name: impl text::IntoFragment<'a>, is_chosen: bool, act: Option<Act>) -> Part<'a> {
    pressable(app, text(name).size(13), Look::Choice { is_chosen }, act.map(Message::Assist)).padding([6, 10]).into()
}

fn drawing(app: &App) -> Part<'_> {
    let words = text(texts::drawing_hint()).size(13).color(app.palette().text_dim);
    line(row![words, choice(app, texts::wipe(), false, Some(Act::Wipe)), choice(app, texts::stop_drawing(), false, Some(Act::Draw(false)))].spacing(8).align_y(Center).wrap())
}

fn screens<'a>(app: &'a App, host: &'a Host) -> Part<'a> {
    let all = host.screens.iter().zip(1..).fold(row![].spacing(6), |all, (screen, number)| {
        all.push(choice(app, screen_name(screen, number), screen.id == host.screen, Some(Act::Screen(screen.id))))
    });
    line(all.wrap())
}

fn screen_name(screen: &Screen, number: usize) -> String {
    let size = if screen.width > 0 && screen.height > 0 { format!("{} × {}", screen.width, screen.height) } else { String::new() };
    let main = if screen.is_main { texts::main_screen() } else { "" };
    let more: Vec<&str> = [main, screen.name.trim(), &size].into_iter().filter(|w| !w.is_empty()).collect();
    if more.is_empty() { texts::screen_number(number) } else { format!("{} ({})", texts::screen_number(number), more.join(", ")) }
}

fn more<'a>(app: &'a App, session: &Session) -> Part<'a> {
    let is_open = session.stage == Stage::Open;
    let mut all = row![choice(app, texts::photo(), false, (session.has_picture && !app.helping.is_saving).then_some(Act::Photo))].spacing(6);
    if let Some(host) = session.assist.host.as_ref().filter(|_| is_open) {
        if host.can_info { all = all.push(choice(app, texts::info(), false, Some(Act::Ask(What::Info)))); }
        if host.can_restart { all = all.push(choice(app, texts::restart(), false, Some(Act::Panel(Some(Panel::Restart))))); }
        if host.is_elevated { all = all.push(choice(app, texts::is_elevated(), true, None)); }
        else if host.can_elevate { all = all.push(choice(app, texts::elevate(), false, Some(Act::Ask(What::Elevate)))); }
    }
    line(all.wrap())
}

fn restart(app: &App) -> Part<'_> {
    let button = |name, look, act| pressable(app, text(name).size(14).font(SEMIBOLD), look, Some(Message::Assist(act))).padding([8, 16]);
    let buttons = row![button(texts::cancel(), Look::Plain, Act::Panel(None)), button(texts::restart(), Look::End, Act::Ask(What::Restart))].spacing(8);
    line(column![warning(app, texts::restart_sure()), buttons].spacing(10))
}

/// Something short that has just happened, over the picture or the list.
pub fn notice<'a>(app: &App) -> Option<Part<'a>> {
    let said = app.session.as_ref().filter(|_| app.page == Page::Live).and_then(|s| s.assist.note(Instant::now()));
    let words = app.helping.notice().or_else(|| said.map(note_text)).filter(|w| !w.is_empty())?;
    let p = app.palette();
    let inner = container(text(words).size(14).font(SEMIBOLD).color(p.text)).padding([10, 16]).max_width(560).style(move |_| card(p.card, p.accent, 8.0));
    Some(container(inner).width(Fill).height(Shrink).center_x(Fill).align_y(Top).padding(14).into())
}

fn note_text(note: Note) -> &'static str {
    match note {
        Note::Sent => texts::asked(),
        Note::Message => texts::chat_news(),
        Note::Answer(_, Outcome::Waiting) => texts::answer_waiting(),
        Note::Answer(_, Outcome::Denied) => texts::answer_denied(),
        Note::Answer(_, Outcome::Busy) => texts::answer_busy(),
        Note::Answer(_, Outcome::Failed) => texts::answer_failed(),
        Note::Answer(_, Outcome::Unsupported) => texts::answer_unsupported(),
        Note::Answer(What::Restart, Outcome::Done) => texts::restarting(),
        Note::Answer(What::Elevate, Outcome::Done) => texts::elevated(),
        Note::Answer(What::Host | What::Info, Outcome::Done) => "",
    }
}

/// Buttons for the bar: drawing, name, is it on, what it does, has it something new.
pub fn entries(app: &App, session: &Session) -> Vec<(&'static str, &'static str, bool, Act, bool)> {
    let is_open = |panel| app.helping.panel == Some(panel);
    let panel = |panel| Act::Panel((!is_open(panel)).then_some(panel));
    let mut all = Vec::new();
    if let Some(host) = session.assist.host.as_ref().filter(|_| session.stage == Stage::Open) {
        if host.screens.len() > 1 { all.push((MONITOR, texts::screen(), is_open(Panel::Screens), panel(Panel::Screens), false)); }
        if host.can_draw { all.push((PEN, texts::draw(), app.helping.is_drawing, Act::Draw(!app.helping.is_drawing), false)); }
        if host.can_chat { all.push((icons::CHAT, texts::chat(), app.helping.talk.is_open, Act::Chat(!app.helping.talk.is_open), session.assist.has_unread())); }
    }
    let is_more = [Panel::More, Panel::Restart, Panel::Facts].into_iter().any(is_open);
    all.push((MORE, texts::more(), is_more, if is_more { Act::Panel(None) } else { Act::Panel(Some(Panel::More)) }, false));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_screens_with_what_is_known() {
        let screen = |name: &str, width| Screen { id: 1, name: name.into(), width, height: 1080, is_main: false };
        assert!(screen_name(&screen("HDMI-1", 1920), 2).ends_with(" 2 (HDMI-1, 1920 × 1080)"));
        assert!(screen_name(&screen("", 0), 3).ends_with(" 3"));
    }
}
