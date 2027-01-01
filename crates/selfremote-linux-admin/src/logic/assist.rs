//! What the other computer offers besides picture, files and command line, and what it answers. Everything here comes from the other side.
use std::time::{Duration, Instant};

use selfremote_core::assist::{normal_mac, Assist, Facts, Outcome, Screen, What};

use super::book::{is_complete, MOST_MACS};
use crate::chat::Chat;

const NOTE_TIME: Duration = Duration::from_secs(6);
/// The other side stops asking a little earlier.
const QUESTION_TIME: Duration = Duration::from_secs(125);
/// Still there after this: the restart was stopped.
const RESTART_TIME: Duration = Duration::from_secs(300);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Host {
    pub can_chat: bool, pub can_draw: bool, pub can_info: bool, pub can_restart: bool, pub can_elevate: bool, pub is_elevated: bool,
    pub screens: Vec<Screen>, pub screen: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note { Sent, Answer(What, Outcome), Message }

#[derive(Default)]
pub struct Assisting {
    /// None: an older help program, or not known yet. Then nothing of this is offered.
    pub host: Option<Host>,
    pub facts: Option<Facts>,
    pub chat: Chat,
    /// Lines of the chat that were on the screen.
    seen: u64,
    asked: Vec<What>,
    note: Option<(Note, Instant)>,
    macs: Vec<String>,
    comeback: Option<(String, Instant)>,
}

impl Assisting {
    /// The line is there again or gone: nobody knows what the other side can do now. The chat stays.
    pub fn start_over(&mut self) {
        let (chat, seen) = (std::mem::take(&mut self.chat), self.seen);
        *self = Self { chat, seen, ..Self::default() };
    }

    pub fn hear(&mut self, assist: Assist, now: Instant) {
        match assist {
            Assist::Host { can_chat, can_draw, can_info, can_restart, can_elevate, is_elevated, screens, screen, wake_macs } => {
                self.host = Some(Host { can_chat, can_draw, can_info, can_restart, can_elevate, is_elevated, screens, screen });
                self.macs = wake_macs.iter().filter_map(|m| normal_mac(m)).take(MOST_MACS).collect();
            }
            Assist::Text { text } if self.offers(|h| h.can_chat) => {
                let before = self.chat.count;
                self.chat.hear(&text);
                if self.chat.count != before { self.note = Some((Note::Message, now + NOTE_TIME)); }
            }
            Assist::Answer { what, outcome, number, facts } => self.answered(what, outcome, number, facts, now),
            _ => {}
        }
    }

    /// Only an answer to a question of this side counts. But somebody over there can still stop a restart that was promised.
    fn answered(&mut self, what: What, outcome: Outcome, number: String, facts: Option<Facts>, now: Instant) {
        let is_stopped = what == What::Restart && outcome == Outcome::Failed && self.comeback.take().is_some();
        if !is_stopped && !self.asked.contains(&what) { return; }
        if outcome == Outcome::Waiting {
            self.note = Some((Note::Answer(what, outcome), now + QUESTION_TIME));
            return;
        }
        self.asked.retain(|w| *w != what);
        let is_useful = match (what, &facts) {
            (What::Info, None) => false,
            (What::Restart, _) => is_complete(&number),
            _ => true,
        };
        let outcome = if outcome == Outcome::Done && !is_useful { Outcome::Failed } else { outcome };
        let mut time = NOTE_TIME;
        if outcome == Outcome::Done {
            match what {
                What::Info => {
                    (self.facts, self.note) = (facts, None);
                    return;
                }
                What::Restart => (self.comeback, time) = (Some((number, now + RESTART_TIME)), QUESTION_TIME),
                What::Host | What::Elevate => {}
            }
        }
        self.note = Some((Note::Answer(what, outcome), now + time));
    }

    /// What has to be sent for a question.
    pub fn ask(&mut self, what: What, now: Instant) -> Assist {
        if !self.asked.contains(&what) { self.asked.push(what); }
        self.note = Some((Note::Sent, now + NOTE_TIME));
        Assist::Ask { what }
    }

    pub fn offers(&self, what: impl Fn(&Host) -> bool) -> bool { self.host.as_ref().is_some_and(what) }
    pub fn note(&self, now: Instant) -> Option<Note> { self.note.filter(|n| now < n.1).map(|n| n.0) }
    pub fn has_unread(&self) -> bool { self.chat.count != self.seen }

    pub fn saw_chat(&mut self) {
        self.seen = self.chat.count;
        if self.note.is_some_and(|n| n.0 == Note::Message) { self.note = None; }
    }

    /// Addresses of an own computer that can wake it, once after they came.
    pub fn take_macs(&mut self) -> Vec<String> { std::mem::take(&mut self.macs) }

    /// The number a restarting computer comes back with.
    pub fn comeback(&self, now: Instant) -> Option<&str> { self.comeback.as_ref().filter(|c| now < c.1).map(|c| c.0.as_str()) }
}

/// `stamp`: 2026-12-31 17:01:02.123
pub fn photo_name(stamp: &str) -> String {
    let time: String = stamp.chars().take_while(|c| *c != '.').filter(|c| *c != ':').map(|c| if c == ' ' { '-' } else { c }).collect();
    format!("SelfRemote-{time}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(can: bool) -> Assist {
        Assist::Host {
            can_chat: can, can_draw: can, can_info: can, can_restart: can, can_elevate: can, is_elevated: false, screens: Vec::new(), screen: 0,
            wake_macs: vec!["AA-BB-CC-DD-EE-FF".into(), "nonsense".into()],
        }
    }

    fn answer(what: What, outcome: Outcome, number: &str) -> Assist { Assist::Answer { what, outcome, number: number.into(), facts: None } }

    #[test]
    fn old_help_programs_offer_nothing() {
        let (mut all, now) = (Assisting::default(), Instant::now());
        all.hear(Assist::Text { text: "x".into() }, now);
        assert!(!all.offers(|_| true) && !all.has_unread());
        all.hear(host(true), now);
        assert!(all.offers(|h| h.can_draw));
        assert_eq!((all.take_macs(), all.take_macs()), (vec!["aa:bb:cc:dd:ee:ff".to_string()], vec![]));
        all.hear(Assist::Text { text: "Hallo".into() }, now);
        assert!(all.has_unread() && all.note(now) == Some(Note::Message));
        all.saw_chat();
        assert!(!all.has_unread() && all.note(now).is_none());
        all.start_over();
        assert!(all.host.is_none() && all.chat.lines().len() == 1);
    }

    #[test]
    fn only_answers_to_own_questions_count() {
        let (mut all, now) = (Assisting::default(), Instant::now());
        all.hear(answer(What::Restart, Outcome::Done, "123456789"), now);
        assert_eq!((all.comeback(now), all.note(now)), (None, None));
        all.ask(What::Info, now);
        all.hear(answer(What::Info, Outcome::Waiting, ""), now);
        assert_eq!(all.note(now + NOTE_TIME), Some(Note::Answer(What::Info, Outcome::Waiting)));
        all.hear(answer(What::Info, Outcome::Done, ""), now);
        assert_eq!(all.note(now), Some(Note::Answer(What::Info, Outcome::Failed)), "without facts there is nothing to show");
        all.ask(What::Info, now);
        all.hear(Assist::Answer { what: What::Info, outcome: Outcome::Done, number: String::new(), facts: Some(Facts::default()) }, now);
        assert!(all.facts.is_some() && all.note(now).is_none());
    }

    #[test]
    fn a_promised_restart_can_be_stopped_later() {
        let (mut all, now) = (Assisting::default(), Instant::now());
        all.ask(What::Restart, now);
        all.hear(answer(What::Restart, Outcome::Done, "12"), now);
        assert_eq!(all.comeback(now), None, "no number, no way back");
        all.ask(What::Restart, now);
        all.hear(answer(What::Restart, Outcome::Done, "123456789"), now);
        assert_eq!((all.comeback(now), all.comeback(now + RESTART_TIME)), (Some("123456789"), None));
        let later = now + Duration::from_secs(170);
        all.hear(answer(What::Restart, Outcome::Failed, ""), later);
        assert_eq!((all.comeback(later), all.note(later)), (None, Some(Note::Answer(What::Restart, Outcome::Failed))));
        all.hear(answer(What::Restart, Outcome::Failed, ""), later + NOTE_TIME);
        assert_eq!(all.note(later + NOTE_TIME), None);
    }

    #[test]
    fn pictures_are_named_after_the_time() {
        assert_eq!(photo_name("2026-12-31 17:01:02.123"), "SelfRemote-2026-12-31-170102.png");
    }
}
