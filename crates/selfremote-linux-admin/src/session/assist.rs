//! Chat, drawing, choice of a screen and questions, and coming back after a restart of the other computer.
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use selfremote_core::assist::{Assist, What};

use super::{Control, Ending, Session, Stage};
use crate::log;
use crate::logic::news::Refusal;
use crate::logic::pen::Piece;
use crate::video;

/// A computer that restarts is called for this long, every five to eight seconds.
const LONGEST_RETURN: Duration = Duration::from_secs(15 * 60);
const PAUSE: Duration = Duration::from_secs(5);
const MORE_PAUSE_MS: u64 = 3000;

impl Control {
    pub fn next_line(&self) -> u32 { self.lines.fetch_add(1, Ordering::Relaxed) }

    pub fn draw(&self, pieces: Vec<Piece>) {
        if !self.is_open() { return; }
        for Piece { id, points, is_done } in pieces {
            self.core.send_assist(&Assist::Stroke { id, points, done: is_done, clear: false });
        }
    }

    pub fn wipe(&self) {
        if self.is_open() { self.core.send_assist(&Assist::Stroke { id: 0, points: Vec::new(), done: true, clear: true }); }
    }
}

impl Session {
    pub fn ask(&mut self, what: What) {
        if self.stage != Stage::Open { return; }
        let question = self.assist.ask(what, Instant::now());
        self.core.send_assist(&question);
    }

    pub fn choose_screen(&self, id: u32) {
        let is_other = self.assist.offers(|h| h.screen != id && h.screens.iter().any(|s| s.id == id));
        if self.stage == Stage::Open && is_other { self.core.send_assist(&Assist::Screen { id }); }
    }

    /// False when it did not go out.
    pub fn say(&mut self, text: &str) -> bool {
        let can_send = self.stage == Stage::Open && self.assist.offers(|h| h.can_chat);
        let is_sent = can_send && self.core.send_assist(&Assist::Text { text: text.trim().into() });
        if is_sent {
            self.assist.chat.say(text);
            self.assist.saw_chat();
        }
        is_sent
    }

    pub fn take_photo(&self) { self.player.ask_photo(); }
    pub fn photo(&self) -> Option<video::Picture> { self.player.photo() }

    /// True when the line ended because the other computer restarts. Then its new number is called.
    pub(super) fn starts_return(&mut self) -> bool {
        let Some(number) = self.assist.comeback(Instant::now()).map(String::from) else { return false };
        log::note(log::Event::Returning);
        self.core.disconnect();
        (self.number, self.lost_at, self.way, self.patience) = (number, Instant::now(), None, None);
        self.line += 1;
        self.assist.start_over();
        self.files.interrupt();
        self.files.close();
        self.terminal.close();
        self.clipboard.stop();
        self.go(Stage::Returning);
        self.call_later();
        true
    }

    /// Nobody there yet. Somebody who said no is not asked again.
    pub(super) fn not_back_yet(&mut self, refusal: Refusal) {
        if matches!(refusal, Refusal::Declined | Refusal::NoReply) {
            self.end(Ending::Refused(refusal));
        } else if self.lost_at.elapsed() >= LONGEST_RETURN {
            self.end(Ending::NotBack);
        } else {
            self.call_later();
        }
    }

    fn call_later(&mut self) {
        let more = u64::from(uuid::Uuid::new_v4().as_bytes()[0]) * MORE_PAUSE_MS / 255;
        self.retry = Some(Instant::now() + PAUSE + Duration::from_millis(more));
    }
}
