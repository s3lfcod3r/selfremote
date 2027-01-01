//! Chat, drawing, the choice of a screen and facts about this computer.
//! Under Wayland the person picks the screen in the desktop's own window, and nothing can be painted over it.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use selfremote_core::assist::{Assist, Outcome, Screen, What};

use super::{Session, Worker};
use crate::bridge::{Bridge, Phase};
use crate::chat::Chat;
use crate::facts;
use crate::stream::lock;
use crate::x11::{can_draw, pick, screens, Monitor, Overlay};

impl Session {
    /// The chat if there is something new in it.
    pub fn chat_after(&self, count: u64) -> Option<Chat> {
        let chat = lock(&self.chat);
        (chat.count != count).then(|| chat.clone())
    }

    /// False when nobody is there to read it.
    pub fn say(&self, text: &str) -> bool {
        let is_sent = self.bridge.send_assist(&Assist::Text { text: text.trim().into() });
        if is_sent {
            lock(&self.chat).say(text);
        }
        is_sent
    }

    /// The question about facts is gone without a yes.
    pub fn tell_no(&self) {
        self.bridge.send_assist(&Assist::answer(What::Info, Outcome::Denied));
    }

    /// The person said yes.
    pub(super) fn tell_facts(&self) {
        tell_facts(&self.bridge, &self.is_telling);
    }
}

/// A disk that does not answer must not stop the session.
fn tell_facts(bridge: &Arc<Bridge>, is_telling: &Arc<AtomicBool>) {
    if is_telling.swap(true, Ordering::AcqRel) {
        return;
    }
    let (bridge, flag) = (bridge.clone(), is_telling.clone());
    let started = std::thread::Builder::new().name("facts".into()).spawn(move || {
        let facts = facts::collect();
        flag.store(false, Ordering::Release);
        // The person may have changed their mind meanwhile.
        if bridge.status().info_allowed {
            bridge.send_assist(&Assist::Answer { what: What::Info, outcome: Outcome::Done, number: String::new(), facts: Some(facts) });
        }
    });
    if started.is_err() {
        is_telling.store(false, Ordering::Release);
    }
}

impl Worker {
    pub(super) fn on_assist(&mut self, assist: Assist) {
        match assist {
            Assist::Ask { what: What::Host } => self.send_host(),
            Assist::Ask { what: What::Info } => if self.bridge.status().info_allowed { tell_facts(&self.bridge, &self.is_telling) },
            Assist::Ask { what } => { self.bridge.send_assist(&Assist::answer(what, Outcome::Unsupported)); }
            Assist::Text { text } => lock(&self.chat).hear(&text),
            Assist::Stroke { clear: true, .. } => self.clear_drawing(),
            Assist::Stroke { id, points, done, .. } => self.draw(id, points, done),
            Assist::Screen { id } => self.choose_screen(id),
            Assist::Host { .. } | Assist::Answer { .. } => {}
        }
    }

    /// Only what is really possible here.
    pub(super) fn send_host(&self) {
        let (all, can_draw) = if self.is_wayland { (Vec::new(), false) } else { (screens(), can_draw()) };
        let screen = pick(&all, self.target.wanted()).map_or(0, |m| m.id);
        self.bridge.send_assist(&Assist::Host {
            can_chat: true, can_draw, can_info: true, can_restart: false, can_elevate: false, is_elevated: false,
            screens: all.into_iter().map(describe).collect(), screen, wake_macs: Vec::new(),
        });
    }

    fn choose_screen(&mut self, id: u32) {
        if self.is_wayland {
            return;
        }
        if let Some(screen) = screens().iter().find(|m| m.id == id) {
            self.clear_drawing();
            self.target.choose(screen);
            self.shared.request_key();
        }
        self.send_host();
    }

    fn draw(&mut self, id: u32, points: Vec<f32>, is_done: bool) {
        let status = self.bridge.status();
        if self.is_wayland || self.stream.is_none() || status.phase != Phase::Running || status.question.is_some() {
            return;
        }
        self.overlay.get_or_insert_with(|| Overlay::start(self.target.clone())).stroke(id, points, is_done);
    }

    pub(super) fn clear_drawing(&self) {
        if let Some(overlay) = &self.overlay {
            overlay.clear();
        }
    }
}

fn describe(screen: Monitor) -> Screen {
    Screen { id: screen.id, name: screen.name, width: screen.area.width, height: screen.area.height, is_main: screen.is_main }
}
