//! One connection to another computer, from the first call until it is over. A new connection needs a new object.
mod assist;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use selfremote_core::assist::{Assist, What};
use sha2::{Digest, Sha256};

use crate::bridge::{Click, Core, Listener, Packet, Sound, WHOLE_SCREEN};
use crate::files::Files;
use crate::log::{self, Problem};
use crate::logic::assist::Assisting;
use crate::logic::event::{AdminEvent, System, Way};
use crate::logic::keyplan::{self, Special, Stroke};
use crate::logic::news::{goes_on, pause_before, News, Refusal};
use crate::logic::picture::{Counter, Quality};
use crate::terminal::Terminal;
use crate::{sound, video};

const ANSWER_TIME: Duration = Duration::from_secs(25);
const SECOND: Duration = Duration::from_secs(1);
const QUIET_AFTER: Duration = Duration::from_millis(3500);
const HOST_STATE_PAUSE: u32 = 2;
const PICTURE_LOG_PAUSE: u32 = 5;
const MOST_CLIPBOARD: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage { Dialing, Waiting, Open, Resuming, /** the other computer restarts */ Returning, Over }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending { Person, OtherPerson, Lost, /** after a restart */ NotBack, Refused(Refusal) }

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Numbers { pub fps: u32, pub kbps: u32, pub rtt: u32 }

enum Said { News(News), Event(Box<AdminEvent>) }

/// What the packets say, for all threads.
struct Feed { counter: Counter, window: u32, screen: (f32, f32) }

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> { value.lock().unwrap_or_else(PoisonError::into_inner) }

/// Mouse and keyboard go straight to the other side, without a detour through the window.
pub struct Control { core: Arc<Core>, feed: Mutex<Feed>, is_open: AtomicBool, /** how many were drawn */ lines: AtomicU32 }

impl Control {
    fn is_open(&self) -> bool { self.is_open.load(Ordering::Relaxed) }
    fn window(&self) -> u32 { lock(&self.feed).window }
    /// In points.
    pub fn screen(&self) -> (f32, f32) { lock(&self.feed).screen }
    pub fn mouse(&self, click: Click) { if self.is_open() { self.core.mouse(self.window(), click); } }
    pub fn key(&self, stroke: Stroke, is_down: bool, is_repeat: bool) { if self.is_open() { self.core.key(self.window(), stroke, is_down, is_repeat); } }
    pub fn write(&self, text: &str) { if self.is_open() && !text.is_empty() { self.core.write(self.window(), text); } }

    pub fn scroll(&self, at: (f32, f32), by: (f32, f32), is_precise: bool, held: u32, system: System) {
        if self.is_open() {
            self.core.scroll(self.window(), at, keyplan::scroll(by.0, by.1, is_precise, system), is_precise, held);
        }
    }

    pub fn press(&self, stroke: Stroke) {
        self.key(stroke, true, false);
        self.key(stroke, false, false);
    }
}

/// One attempt. What an old one still reports does not count any more.
struct Ear { line: u64, said: Sender<(u64, Said)>, control: Arc<Control>, player: Arc<video::Player>, sound: Arc<sound::Player>, wake: fn() }

impl Ear {
    fn tell(&self, said: Said) {
        let _ = self.said.send((self.line, said));
        (self.wake)();
    }
}

impl Listener for Ear {
    fn news(&self, news: News) { self.tell(Said::News(news)); }
    fn event(&self, event: AdminEvent) { self.tell(Said::Event(Box::new(event))); }

    fn picture(&self, picture: Packet) {
        let mut feed = lock(&self.control.feed);
        feed.counter.add(picture.data.len(), Instant::now());
        (feed.window, feed.screen) = (picture.window, picture.screen);
        drop(feed);
        // The other side was asked for H.264 only.
        if !picture.is_hevc { self.player.play(picture.data, picture.is_key); }
    }

    fn sound(&self, sound: Sound) { self.sound.play(&sound); }
}

pub struct Session {
    pub number: String,
    pub name: String,
    pub stage: Stage,
    pub way: Option<Way>,
    pub system: System,
    pub can_control: bool,
    pub is_quiet: bool,
    pub numbers: Numbers,
    pub has_sound: bool,
    pub quality: Quality,
    pub cursor: String,
    /// How large the pictures are sent.
    pub picture_size: (u32, u32),
    /// The first picture of this line is here.
    pub has_picture: bool,
    pub control: Arc<Control>,
    pub files: Files,
    pub terminal: Terminal,
    pub assist: Assisting,
    ending: Option<Ending>,
    core: Arc<Core>,
    player: Arc<video::Player>,
    sound: Arc<sound::Player>,
    clipboard: Clipboard,
    said: Receiver<(u64, Said)>,
    teller: Sender<(u64, Said)>,
    wake: fn(),
    line: u64,
    patience: Option<Instant>,
    retry: Option<Instant>,
    attempt: usize,
    lost_at: Instant,
    last_event: Instant,
    last_second: Instant,
    seconds: u32,
}

impl Session {
    /// `wake`: something has changed, `advance` should be called soon. None when this computer cannot show pictures.
    pub fn start(core: Arc<Core>, number: String, name: String, wake: fn()) -> Option<Self> {
        let now = Instant::now();
        let feed = Mutex::new(Feed { counter: Counter::default(), window: WHOLE_SCREEN, screen: (0.0, 0.0) });
        let control = Arc::new(Control { core: core.clone(), feed, is_open: AtomicBool::new(false), lines: AtomicU32::new(1) });
        let asking = control.clone();
        let player = video::Player::start(wake, move || if asking.is_open() { asking.core.request_key(asking.window()) });
        let Some(player) = player.map(Arc::new) else {
            log::problem(Problem::Decoder, 0);
            return None;
        };
        let sound = Arc::new(sound::Player::start(|| log::problem(Problem::Sound, 0))?);
        let (teller, said) = channel();
        let mut session = Self {
            number, name, stage: Stage::Dialing, way: None, system: System::Windows, can_control: true, is_quiet: false, numbers: Numbers::default(), has_sound: true,
            quality: Quality::default(), cursor: String::new(), picture_size: (0, 0), has_picture: false, control, files: Files::new(core.clone(), wake),
            terminal: Terminal::new(core.clone()), assist: Assisting::default(), ending: None, core, player, sound, clipboard: Clipboard::default(), said, teller, wake, line: 0, patience: None,
            retry: None, attempt: 0, lost_at: now, last_event: now, last_second: now, seconds: 0,
        };
        log::note(log::Event::Connecting);
        session.dial();
        Some(session)
    }

    /// Handles what has arrived. Returns texts for the clipboard of this computer.
    pub fn advance(&mut self, now: Instant) -> Vec<String> {
        let mut texts = Vec::new();
        while let Ok((line, said)) = self.said.try_recv() {
            if line != self.line || self.stage == Stage::Over { continue; }
            match said {
                Said::News(news) => self.hear(news),
                Said::Event(event) => texts.extend(self.receive(&event)),
            }
        }
        if self.patience.is_some_and(|at| now >= at) {
            self.core.disconnect();
            self.failed(Refusal::Unreachable);
        }
        if self.retry.is_some_and(|at| now >= at) && matches!(self.stage, Stage::Resuming | Stage::Returning) {
            self.retry = None;
            self.dial();
        }
        if self.stage == Stage::Open {
            self.terminal.tick(now);
            if now.saturating_duration_since(self.last_second) >= SECOND { self.count(now); }
        }
        texts
    }

    pub fn ending(&self) -> Option<Ending> { self.ending }
    pub fn take_picture(&self) -> Option<video::Picture> { self.player.take() }
    /// In real pixels.
    pub fn set_view(&self, view: (f32, f32)) { self.player.set_view(view); }

    pub fn end(&mut self, ending: Ending) {
        if self.stage == Stage::Over { return; }
        let was_open = matches!(self.stage, Stage::Open | Stage::Resuming | Stage::Returning);
        (self.patience, self.retry) = (None, None);
        self.files.interrupt();
        self.files.close();
        self.terminal.close();
        self.clipboard.stop();
        self.sound.set(false);
        if self.stage == Stage::Open { self.core.stop_screen(); }
        self.core.disconnect();
        self.line += 1;
        self.go(Stage::Over);
        if was_open { log::note(log::Event::Ended { by_person: ending == Ending::Person }); }
        self.ending = Some(ending);
    }

    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.control.is_open.store(stage == Stage::Open, Ordering::Relaxed);
    }

    fn dial(&mut self) {
        self.line += 1;
        self.patience = Some(Instant::now() + ANSWER_TIME);
        let ear = Ear {
            line: self.line, said: self.teller.clone(), control: self.control.clone(), player: self.player.clone(), sound: self.sound.clone(), wake: self.wake,
        };
        if !self.core.connect(&self.number, Arc::new(ear)) { self.failed(Refusal::Unreachable); }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Step => {}
            News::Waiting => {
                // The other person takes as long as it takes, the help program there sets the limit.
                self.patience = None;
                if matches!(self.stage, Stage::Dialing | Stage::Returning) {
                    log::note(log::Event::Asked);
                    self.go(Stage::Waiting);
                }
            }
            News::Connected(name) => self.connected(name),
            News::Failed(refusal) => self.failed(refusal),
            News::Lost => if self.stage == Stage::Open && !self.starts_return() { self.interrupted() },
            News::Ended => if self.stage == Stage::Open && !self.starts_return() { self.end(Ending::OtherPerson) },
        }
    }

    fn connected(&mut self, host: String) {
        (self.patience, self.attempt) = (None, 0);
        if self.name.is_empty() { self.name = host; }
        log::note(if self.stage == Stage::Resuming { log::Event::Resumed } else { log::Event::Connected });
        (self.last_event, self.last_second) = (Instant::now(), Instant::now());
        (self.has_picture, self.can_control, self.is_quiet) = (false, true, false);
        self.player.start_over();
        self.assist.start_over();
        self.go(Stage::Open);
        self.core.send_assist(&Assist::Ask { what: What::Host });
        self.core.set_sound(self.has_sound);
        self.core.set_quality(self.quality, false);
        self.core.request_apps();
        self.core.start_screen();
        self.core.ask_host_state();
        self.clipboard.start();
    }

    fn failed(&mut self, refusal: Refusal) {
        self.patience = None;
        self.line += 1;
        if self.stage == Stage::Returning {
            self.not_back_yet(refusal);
        } else if self.stage != Stage::Resuming {
            log::problem(match refusal {
                Refusal::Declined | Refusal::NoReply | Refusal::Busy => Problem::NoAnswer,
                Refusal::TooOften => Problem::RateLimit,
                Refusal::UnknownNumber | Refusal::Unreachable => Problem::Connect,
            }, 0);
            self.end(Ending::Refused(refusal));
        } else if goes_on(refusal, self.lost_at.elapsed()) {
            self.try_again();
        } else {
            self.end(Ending::Lost);
        }
    }

    fn interrupted(&mut self) {
        log::note(log::Event::Interrupted);
        (self.lost_at, self.attempt, self.way) = (Instant::now(), 0, None);
        self.line += 1;
        self.files.interrupt();
        self.terminal.interrupt();
        self.assist.start_over();
        self.clipboard.stop();
        self.go(Stage::Resuming);
        self.try_again();
    }

    fn try_again(&mut self) {
        self.retry = Some(Instant::now() + pause_before(self.attempt));
        self.attempt += 1;
    }

    fn receive(&mut self, event: &AdminEvent) -> Option<String> {
        if self.stage != Stage::Open { return None; }
        self.last_event = Instant::now();
        if self.files.receive(event) || self.terminal.receive(event) { return None; }
        match event.what.as_str() {
            "link_quality" => self.show_link(event),
            "host_state" => self.set_control(event.can_control.unwrap_or(true)),
            "assist" => if let Some(assist) = event.assist.clone() { self.assist.hear(assist, self.last_event) },
            "cursor" => self.cursor = event.kind.clone().unwrap_or_default(),
            "clipboard_sync" => if event.clip_kind.unwrap_or(0) == 0 { return event.text.as_deref().and_then(|t| self.clipboard.take(t)) },
            _ => {}
        }
        None
    }

    fn show_link(&mut self, event: &AdminEvent) {
        if let Some(name) = event.peer_os.as_deref().filter(|n| !n.is_empty()) { self.system = System::named(name); }
        if let Some(rtt) = event.rtt_ms { self.numbers.rtt = rtt; }
        let way = Way::named(event.link_mode.as_deref());
        if self.way != Some(way) {
            self.way = Some(way);
            log::note(log::Event::Way(way));
        }
    }

    fn set_control(&mut self, is_allowed: bool) {
        if is_allowed == self.can_control { return; }
        self.can_control = is_allowed;
        log::note(log::Event::Control(is_allowed));
        if is_allowed { self.clipboard.start() } else { self.clipboard.stop() }
    }

    fn count(&mut self, now: Instant) {
        (self.last_second, self.seconds) = (now, self.seconds + 1);
        if self.seconds % HOST_STATE_PAUSE == 0 { self.core.ask_host_state(); }
        let feed = lock(&self.control.feed);
        (self.numbers.fps, self.numbers.kbps) = feed.counter.numbers(now);
        let last = feed.counter.last().map_or(self.last_event, |at| at.max(self.last_event));
        drop(feed);
        self.is_quiet = now.saturating_duration_since(last) > QUIET_AFTER;
        if self.seconds % PICTURE_LOG_PAUSE == 0 && self.numbers.fps > 0 {
            log::note(log::Event::Picture { fps: self.numbers.fps, size: self.picture_size, kbps: self.numbers.kbps, rtt: self.numbers.rtt });
        }
    }

    pub fn set_sound(&mut self, is_on: bool) {
        self.has_sound = is_on;
        self.sound.set(is_on);
        self.core.set_sound(is_on);
    }

    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
        self.core.set_quality(quality, false);
    }

    pub fn press(&self, key: Special) { self.control.press(key.stroke()); }

    pub fn wants_clipboard(&self) -> bool { self.clipboard.is_on }

    /// What is in the clipboard of this computer now.
    pub fn saw_clipboard(&mut self, text: &str) {
        if let Some(hash) = self.clipboard.look(text) { self.core.clipboard(&hash, text); }
    }

    /// For "paste": the other side gets the text now, also one that was copied before the session.
    pub fn paste(&mut self, text: Option<&str>, stroke: Stroke) {
        if let Some((hash, text)) = text.and_then(|t| Some((self.clipboard.offer(t)?, t))) { self.core.clipboard(&hash, text); }
        self.control.press(stroke);
    }
}

impl Drop for Session {
    fn drop(&mut self) { self.end(Ending::Person); }
}

/// Text goes both ways while control is allowed. What was copied before that stays private.
#[derive(Default)]
struct Clipboard { is_on: bool, seen: Option<String> }

impl Clipboard {
    fn start(&mut self) { if !self.is_on { *self = Self { is_on: true, seen: None }; } }
    fn stop(&mut self) { self.is_on = false; }

    fn look(&mut self, text: &str) -> Option<String> {
        if !self.is_on { return None; }
        let hash = hash(text);
        let before = self.seen.replace(hash.clone());
        (before.is_some_and(|b| b != hash) && is_sendable(text)).then_some(hash)
    }

    fn offer(&mut self, text: &str) -> Option<String> {
        if !self.is_on || !is_sendable(text) { return None; }
        let hash = hash(text);
        self.seen = Some(hash.clone());
        Some(hash)
    }

    /// From the other side. It is not sent back.
    fn take(&mut self, text: &str) -> Option<String> {
        if !self.is_on || !is_sendable(text) { return None; }
        self.seen = Some(hash(text));
        Some(text.into())
    }
}

fn is_sendable(text: &str) -> bool { !text.is_empty() && text.len() <= MOST_CLIPBOARD }
fn hash(text: &str) -> String { Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_copied_before_stays_here() {
        let mut clipboard = Clipboard::default();
        assert_eq!((clipboard.look("old"), clipboard.offer("old"), clipboard.take("x")), (None, None, None));
        clipboard.start();
        assert_eq!(clipboard.look("old"), None);
        assert_eq!(clipboard.look("new"), Some(hash("new")));
        assert_eq!(clipboard.look("new"), None);
        assert_eq!(clipboard.take("theirs"), Some("theirs".into()));
        assert_eq!(clipboard.look("theirs"), None, "not sent back");
        assert_eq!(clipboard.look(&"a".repeat(MOST_CLIPBOARD + 1)), None);
        assert_eq!(clipboard.offer("new"), Some(hash("new")), "pasting sends it even when it is old");
        clipboard.stop();
        clipboard.start();
        assert_eq!(clipboard.look("between"), None);
    }
}
