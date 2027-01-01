//! Writing to each other, next to the picture.
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{column, container, operation, row, scrollable, text};
use iced::{Center, Fill, Pixels, Task};

use super::assist::Act;
use super::icons;
use super::parts::{field, icon_button, pressable, Part};
use super::style::{Look, SEMIBOLD};
use super::{App, Keyboard, Message};
use crate::session::{Session, Stage};
use crate::{chat, texts};

const FIELD: &str = "chat";

#[derive(Default)]
pub struct Talk { pub is_open: bool, draft: String, has_failed: bool }

impl App {
    pub(super) fn open_chat(&mut self, is_open: bool) -> Task<Message> {
        self.helping.talk.is_open = is_open;
        if is_open {
            self.keyboard = Keyboard::Chat;
            return operation::focus(FIELD);
        }
        if self.keyboard == Keyboard::Chat { self.keyboard = Keyboard::Screen; }
        Task::none()
    }

    /// After a click anywhere: does the field of the chat have the keyboard now?
    pub(super) fn look_for_field(&self) -> Task<Message> {
        if self.helping.talk.is_open { operation::is_focused(FIELD).map(|is| Message::Assist(Act::ChatField(is))) } else { Task::none() }
    }

    pub(super) fn chat_field(&mut self, has_focus: bool) {
        if has_focus { self.keyboard = Keyboard::Chat; } else if self.keyboard == Keyboard::Chat { self.keyboard = Keyboard::Screen; }
    }

    pub(super) fn write(&mut self, text: &str) {
        let talk = &mut self.helping.talk;
        (talk.draft, talk.has_failed, self.keyboard) = (chat::short(text), false, Keyboard::Chat);
    }

    pub(super) fn send_chat(&mut self) {
        let (Some(session), talk) = (&mut self.session, &mut self.helping.talk) else { return };
        if talk.draft.trim().is_empty() { return; }
        talk.has_failed = !session.say(&talk.draft);
        if !talk.has_failed { talk.draft.clear(); }
    }
}

pub fn pane<'a>(app: &'a App, session: &'a Session) -> Part<'a> {
    let p = app.palette();
    let talk = &app.helping.talk;
    let head = row![text(texts::chat()).size(15).font(SEMIBOLD).width(Fill), icon_button(app, icons::CLOSE, texts::close(), Message::Assist(Act::Chat(false)))].align_y(Center);
    let can_send = session.stage == Stage::Open && session.assist.offers(|h| h.can_chat) && !talk.draft.trim().is_empty();
    let send = pressable(app, text(texts::chat_send()).size(14).font(SEMIBOLD), Look::Main, can_send.then_some(Message::Assist(Act::Send))).padding([11, 14]);
    let input = field(app, texts::chat_hint(), &talk.draft, false, 14.0, |text| Message::Assist(Act::Write(text))).id(FIELD).on_submit(Message::Assist(Act::Send));
    let mut all = column![head, lines(app, session), row![input, send].spacing(8).align_y(Center)].spacing(8);
    if talk.has_failed { all = all.push(text(texts::chat_failed()).size(13).color(p.text_dim)); }
    container(all).padding(10).height(Fill).into()
}

fn lines<'a>(app: &'a App, session: &'a Session) -> Part<'a> {
    let p = app.palette();
    let words = |content: &'a str, color| text(content).size(14).line_height(LineHeight::Absolute(Pixels(20.0))).color(color).wrapping(Wrapping::WordOrGlyph).width(Fill);
    let mut all = column![].spacing(10).width(Fill).padding([4, 12]);
    if session.assist.chat.lines().is_empty() { all = all.push(words(texts::chat_empty(), p.text_dim)); }
    for line in session.assist.chat.lines() {
        let (name, color) = if line.is_own { (texts::chat_you(), p.text_dim) } else { (texts::chat_other(), p.accent_text) };
        all = all.push(column![text(name).size(12).font(SEMIBOLD).color(color), words(&line.text, p.text)].spacing(1));
    }
    scrollable(all).anchor_bottom().width(Fill).height(Fill).into()
}
