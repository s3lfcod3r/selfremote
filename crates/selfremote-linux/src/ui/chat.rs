//! Writing to each other. A new message opens this part without taking the keyboard from the person.
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{column, container, operation, row, scrollable, text, text_input};
use iced::{Border, Center, Element, Fill, Pixels, Task};

use super::icons::{self, icon};
use super::style::{Look, Palette, NORMAL, SEMIBOLD};
use super::view::pressable_maybe;
use super::{App, Message};
use crate::chat::{short, Chat};
use crate::texts;

const HEIGHT: f32 = 190.0;
const FIELD: &str = "chat";
const NOTHING: &str = "nothing";

#[derive(Default)]
pub struct Talk { pub chat: Chat, pub draft: String, pub is_open: bool, pub has_failed: bool }

impl App {
    /// Something new is shown at once, but the keyboard stays where it is.
    pub(super) fn look_at_chat(&mut self) {
        let Some(chat) = self.session.as_ref().and_then(|s| s.chat_after(self.talk.chat.count)) else { return };
        let is_heard = chat.lines().last().is_some_and(|l| !l.is_own);
        self.talk.chat = chat;
        if is_heard {
            (self.talk.is_open, self.is_small) = (true, false);
        }
    }

    pub(super) fn open_chat(&mut self, is_open: bool) -> Task<Message> {
        (self.talk.is_open, self.focus) = (is_open, None);
        if is_open { operation::focus(FIELD) } else { Task::none() }
    }

    pub(super) fn write(&mut self, text: &str) {
        (self.talk.draft, self.talk.has_failed, self.focus) = (short(text), false, None);
    }

    pub(super) fn send_chat(&mut self) {
        let Some(session) = self.session.as_ref().filter(|_| !self.talk.draft.trim().is_empty()) else { return };
        if session.say(&self.talk.draft) {
            self.talk.draft.clear();
        } else {
            self.talk.has_failed = true;
        }
        self.look_at_chat();
    }
}

/// The field has its own focus. Only one of both may be visible.
pub fn focus_field(is_field: bool) -> Task<Message> {
    operation::focus(if is_field { FIELD } else { NOTHING })
}

pub fn button(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let name = row![icon(icons::CHAT, 18.0, p.text), text(texts::chat()).size(14).font(SEMIBOLD)].spacing(8).align_y(Center);
    pressable_maybe(app, name, Look::Plain, Message::OpenChat(true), true).padding([6, 12]).into()
}

pub fn panel(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let close = pressable_maybe(app, container(icon(icons::CLOSE, 14.0, p.text_dim)).center(Fill), Look::Frame, Message::OpenChat(false), true);
    let head = row![text(texts::chat()).size(14).font(SEMIBOLD).width(Fill), close.padding(0).width(28).height(28)].align_y(Center);
    let can_send = !app.talk.draft.trim().is_empty() && !app.status.interrupted;
    let send = pressable_maybe(app, text(texts::chat_send()).size(14).font(SEMIBOLD), Look::Main, Message::SendChat, can_send).padding([9, 14]);
    let mut all = column![head, lines(app), row![field(app), send].spacing(8).align_y(Center)].spacing(8);
    if app.talk.has_failed {
        all = all.push(text(texts::chat_failed()).size(13).color(p.text_dim));
    }
    all.into()
}

fn lines(app: &App) -> Element<'_, Message> {
    let p = app.palette();
    let words = |content: &str, color| text(content.to_string()).size(14).line_height(LineHeight::Absolute(Pixels(20.0))).color(color).wrapping(Wrapping::WordOrGlyph).width(Fill);
    let mut all = column![].spacing(8).width(Fill).padding([8, 12]);
    if app.talk.chat.lines().is_empty() {
        all = all.push(words(texts::chat_empty(), p.text_dim));
    }
    for line in app.talk.chat.lines() {
        let (name, color) = if line.is_own { (texts::chat_you(), p.text_dim) } else { (texts::chat_other(), p.accent_text) };
        all = all.push(column![text(name).size(12).font(SEMIBOLD).color(color), words(&line.text, p.text)].spacing(1));
    }
    container(scrollable(all).anchor_bottom().width(Fill).height(Fill)).height(HEIGHT).width(Fill).style(move |_| frame(p)).into()
}

fn frame(p: Palette) -> container::Style {
    container::Style { background: Some(p.control.into()), border: Border { color: p.control_border, width: 1.0, radius: 8.0.into() }, ..Default::default() }
}

fn field(app: &App) -> text_input::TextInput<'_, Message> {
    let p = app.palette();
    text_input(texts::chat_hint(), &app.talk.draft).id(FIELD).on_input(Message::Write).on_submit(Message::SendChat).size(14).padding([9, 10]).font(NORMAL)
        .style(move |_, status| {
            let has_focus = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: p.control.into(), icon: p.text_dim, placeholder: p.text_dim, value: p.text, selection: p.accent.scale_alpha(0.4),
                border: Border { color: if has_focus { p.accent } else { p.control_border }, width: if has_focus { 2.0 } else { 1.0 }, radius: 6.0.into() },
            }
        })
}
