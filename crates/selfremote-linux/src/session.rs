//! One number and at most one help session. The core refuses everything until `answer` said yes;
//! this part only carries the picture, sound and input. A new number needs a new object.
mod assist;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::bridge::{Bridge, ControlEvent, FromCore, Phase, Status, Tool};
use crate::cast::CastScreen;
use crate::chat::Chat;
use crate::clipboard::Clipboard;
use crate::desk::{Desk, DeskInput, Grant, ShareEvent};
use crate::input::{Action, Injector, Press, Translator};
use crate::log::{self, Problem, ScreenWord};
use crate::quality::{Budget, Choice, Line, Tier};
use crate::sound::ComputerSound;
use crate::stream::{lock, OpenScreen, Shared, Stream, DESKTOP};
use crate::voice::{Voice, VoiceState};
use crate::system::is_wayland;
use crate::x11::{Overlay, PointerWatch, Target, X11Input, X11Screen};
use crate::{keys, texts};

const DESKTOP_APP: &str = "__openuu_full_desktop__";
/// Messages about the line come in bursts. They take effect together, and none puts off an earlier one.
const MERGE: Duration = Duration::from_millis(200);
/// Several files arrive one by one; they belong into the clipboard together.
const FILE_GROUP: Duration = Duration::from_millis(140);
const CALLBACK_GRACE: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(3600);
const KEY_V: u32 = 9;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScreenState { #[default] Fine, /** the desktop asks which one */ Asking, Missing }

/// What the window has to say about the screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shown { pub screen: ScreenState, /** control is not possible here */ pub is_watch_only: bool }

enum Event { Core(FromCore), SetControl(bool), Question, Share(ShareEvent), ShowScreen, ScreenBroken, /** plugged in, gone or moved */ Screens, Quit }

pub struct Session {
    bridge: Arc<Bridge>,
    voice: Arc<Mutex<Voice>>,
    shown: Arc<Mutex<Shown>>,
    chat: Arc<Mutex<Chat>>,
    /// Facts are being collected right now.
    is_telling: Arc<AtomicBool>,
    events: Sender<Event>,
    worker: Option<JoinHandle<()>>,
}

impl Session {
    pub fn start(desk: &Desk) -> Option<Self> {
        let (events, receiver) = channel();
        let Some(bridge) = Bridge::start(events.clone(), Event::Core) else {
            log::problem(Problem::Core, 0);
            return None;
        };
        let bridge = Arc::new(bridge);
        let voice = Arc::new(Mutex::new(Voice::new(bridge.clone())));
        let shown = Arc::default();
        let worker = Worker::new(bridge.clone(), voice.clone(), Arc::clone(&shown), desk.clone(), events.clone());
        let (chat, is_telling) = (worker.chat.clone(), worker.is_telling.clone());
        let worker = std::thread::Builder::new().name("session".into()).spawn(move || worker.run(&receiver)).ok()?;
        Some(Self { bridge, voice, shown, chat, is_telling, events, worker: Some(worker) })
    }

    pub fn status(&self) -> Status {
        self.bridge.status()
    }

    pub fn number(&self) -> String {
        self.bridge.number()
    }

    pub fn shown(&self) -> Shown {
        *lock(&self.shown)
    }

    pub fn voice_state(&self) -> VoiceState {
        lock(&self.voice).state()
    }

    pub fn set_microphone(&self, is_on: bool) {
        lock(&self.voice).set_microphone(is_on);
    }

    /// Only counts while somebody asks.
    pub fn answer(&self, allow: bool, control: bool) -> bool {
        let status = self.status();
        status.phase == Phase::Asking && self.bridge.answer(status.request, allow, control)
    }

    pub fn set_control(&self, allowed: bool) {
        self.bridge.set_control(allowed);
        let _ = self.events.send(Event::SetControl(allowed));
    }

    pub fn set_tool(&self, tool: Tool, allowed: bool) {
        if self.bridge.set_tool(tool, allowed) && allowed && tool == Tool::Info {
            self.tell_facts();
        }
    }

    /// The core lets nothing through while a question is open, so a held key would stay down. Nor may a drawing cover it.
    pub fn on_question(&self) {
        let _ = self.events.send(Event::Question);
    }

    pub fn show_screen(&self) {
        let _ = self.events.send(Event::ShowScreen);
    }
}

/// Ends the session at once and makes the number worthless.
impl Drop for Session {
    fn drop(&mut self) {
        self.set_microphone(false);
        self.bridge.stop();
        let _ = self.events.send(Event::Quit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        // Callbacks that are already on their way get time to finish.
        let bridge = self.bridge.clone();
        std::thread::spawn(move || {
            std::thread::sleep(CALLBACK_GRACE);
            drop(bridge);
        });
    }
}

/// The kind of session decides. DISPLAY is set under Wayland as well and says nothing.

struct Worker {
    bridge: Arc<Bridge>,
    voice: Arc<Mutex<Voice>>,
    shown: Arc<Mutex<Shown>>,
    desk: Desk,
    events: Sender<Event>,
    is_wayland: bool,
    /// The shown screen, only on an X server.
    target: Arc<Target>,
    overlay: Option<Overlay>,
    chat: Arc<Mutex<Chat>>,
    is_telling: Arc<AtomicBool>,
    shared: Arc<Shared>,
    stream: Option<Stream>,
    pointer: Option<PointerWatch>,
    input: Option<Box<dyn Injector>>,
    translator: Translator,
    clipboard: Option<Clipboard>,
    sound: Option<ComputerSound>,
    wants_sound: bool,
    line: Line,
    line_due: Option<Instant>,
    knows_way: bool,
    files: Vec<PathBuf>,
    files_due: Option<(Instant, bool)>,
}

impl Worker {
    fn new(bridge: Arc<Bridge>, voice: Arc<Mutex<Voice>>, shown: Arc<Mutex<Shown>>, desk: Desk, events: Sender<Event>) -> Self {
        Self {
            bridge, voice, shown, desk, events, is_wayland: is_wayland(), target: Arc::default(), overlay: None, chat: Arc::default(), is_telling: Arc::default(),
            shared: Arc::default(), stream: None, pointer: None, input: None, translator: Translator::default(), clipboard: None, sound: None, wants_sound: true,
            line: Line::default(), line_due: None, knows_way: false, files: Vec::new(), files_due: None,
        }
    }

    fn run(mut self, events: &Receiver<Event>) {
        loop {
            let due = [self.line_due, self.files_due.map(|f| f.0)].into_iter().flatten().min();
            let wait = due.map_or(IDLE, |at| at.saturating_duration_since(Instant::now()));
            match events.recv_timeout(wait) {
                Ok(Event::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.apply_due(Instant::now());
        }
        self.pause();
        self.stream = None;
        self.desk.unshare();
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Core(FromCore::Control(message)) => self.on_message(*message),
            Event::Core(FromCore::Status(text)) => self.on_status(&text),
            Event::SetControl(allowed) => self.on_control(allowed),
            Event::Question => {
                self.release();
                self.clear_drawing();
            }
            Event::Screens => self.send_host(),
            Event::Share(event) => self.on_share(event),
            Event::ShowScreen => self.start_stream(),
            Event::ScreenBroken => {
                log::problem(Problem::NoScreen, 0);
                self.stream = None;
                self.show(|s| s.screen = ScreenState::Missing);
            }
            Event::Quit => {}
        }
    }

    fn show(&self, change: impl FnOnce(&mut Shown)) {
        change(&mut lock(&self.shown));
    }

    fn apply_due(&mut self, now: Instant) {
        if self.line_due.is_some_and(|at| at <= now) {
            self.line_due = None;
            let line = self.line;
            self.shared.change(|l| *l = line);
        }
        if let Some((_, should_paste)) = self.files_due.filter(|f| f.0 <= now) {
            self.files_due = None;
            self.offer_files(should_paste);
        }
    }

    fn on_status(&mut self, text: &str) {
        let text = text.to_lowercase();
        if text.starts_with("client connected:") {
            self.desk.keep_awake(true);
            (self.line, self.line_due, self.knows_way) = (Line::default(), None, false);
            self.shared.reset();
            if self.bridge.status().control {
                self.start_clipboard();
            }
            self.send_apps();
            self.send_host();
            self.shared.request_key();
        } else if text.contains("disconnected") {
            self.pause();
        }
    }

    /// Nobody is there any more, but the same person may come back within two minutes.
    fn pause(&mut self) {
        self.shared.set_paused(true);
        self.pointer = None;
        self.overlay = None;
        self.clipboard = None;
        self.sound = None;
        self.desk.keep_awake(false);
        self.release();
    }

    fn on_control(&mut self, allowed: bool) {
        if !allowed {
            self.clipboard = None;
            return self.release();
        }
        self.start_clipboard();
        self.send_apps();
        // Without control the desktop was only asked for the picture.
        if self.is_wayland && self.input.is_none() && self.stream.is_some() {
            self.share();
        }
    }

    fn start_clipboard(&mut self) {
        if self.clipboard.is_none() {
            self.clipboard = Some(Clipboard::start(self.bridge.clone()));
        }
    }

    fn release(&mut self) {
        if let Some(input) = &mut self.input {
            input.release_all();
        }
    }

    fn on_message(&mut self, message: ControlEvent) {
        match message.kind.as_str() {
            "link_quality" => {
                let tier = Tier::parse(message.link_mode.as_deref().unwrap_or(""));
                if tier != self.line.tier || !std::mem::replace(&mut self.knows_way, true) {
                    log::note(log::Event::Way(tier));
                }
                let budget = self.line.budget.filter(|_| tier == self.line.tier);
                self.change_line(Line { tier, rtt: message.rtt_ms.unwrap_or(0), budget, ..self.line });
            }
            "relay_budget" => self.change_line(Line { budget: Budget::from_event(&message), ..self.line }),
            "stream_quality" => {
                let choice = Choice { mode: message.quality_mode, edge: message.max_long_edge, fps: message.max_fps, kbps: message.max_bitrate_kbps };
                self.change_line(Line { choice, ..self.line });
            }
            "congestion_hint" => self.shared.congested(),
            "list_apps_req" => self.send_apps(),
            "start_session" => {
                let is_desktop = message.bundle_id.as_deref() == Some(DESKTOP_APP) || message.window_id == Some(DESKTOP);
                if is_desktop { self.start_stream() }
            }
            "stop_session" => if message.window_id == Some(DESKTOP) { self.shared.set_paused(true) },
            "request_keyframe" => self.shared.request_key(),
            "audio_control" => {
                self.wants_sound = message.audio_enabled.unwrap_or(true);
                if let Some(sound) = &self.sound { sound.set_wanted(self.wants_sound) }
            }
            "voice" => if let Some(data) = &message.data_b64 { lock(&self.voice).play(data) },
            "clipboard_sync" => if let (0, Some(text), Some(clipboard)) = (message.clip_kind, message.text, &self.clipboard) {
                clipboard.set_text(text);
            },
            "file_drop" => self.collect_file(&message),
            "assist" => if let Some(assist) = message.assist { self.on_assist(assist) },
            _ => if let Some(input) = &mut self.input {
                self.translator.translate(message).into_iter().for_each(|action| input.inject(action));
            },
        }
    }

    fn change_line(&mut self, line: Line) {
        if line != self.line {
            self.line = line;
            self.line_due.get_or_insert_with(|| Instant::now() + MERGE);
        }
    }

    fn collect_file(&mut self, message: &ControlEvent) {
        let Some(path) = message.local_path.as_ref().map(PathBuf::from).filter(|p| p.is_file()) else { return };
        self.files.push(path);
        let should_paste = message.window_id.is_some_and(|w| w != 0);
        self.files_due.get_or_insert_with(|| (Instant::now() + FILE_GROUP, should_paste));
    }

    fn offer_files(&mut self, should_paste: bool) {
        let files = std::mem::take(&mut self.files);
        let Some(clipboard) = &self.clipboard else { return };
        clipboard.set_files(files);
        if let (true, Some(input)) = (should_paste, &mut self.input) {
            for is_down in [true, false] {
                input.inject(Action::Key(Press { code: KEY_V, is_down, is_repeat: false, modifiers: keys::CTRL }));
            }
        }
    }

    /// The whole screen is all there is to see here.
    fn send_apps(&self) {
        let apps = serde_json::json!([{
            "bundle_id": DESKTOP_APP, "name": "Full Desktop", "english_name": "Full Desktop", "pid": 0, "window_count": 1,
            "cannot_quit": true, "windows": [],
        }]);
        self.bridge.send_apps(&apps.to_string());
    }

    fn start_stream(&mut self) {
        if self.bridge.status().phase != Phase::Running {
            return;
        }
        if self.sound.is_none() {
            let heard = lock(&self.voice).heard.clone();
            self.sound = Some(ComputerSound::start(self.bridge.clone(), heard, self.wants_sound));
        }
        if self.stream.is_some() {
            self.shared.set_paused(false);
            self.shared.request_key();
        } else if self.is_wayland {
            return self.share();
        } else {
            let (target, events) = (self.target.clone(), self.events.clone());
            let on_change = Box::new(move || { let _ = events.send(Event::Screens); });
            self.open_stream(Box::new(move || X11Screen::open(target, on_change).map(|s| Box::new(s) as _)));
            self.input = X11Input::open(self.target.clone()).map(|i| Box::new(i) as _);
            if self.input.is_none() {
                self.only_watching();
            }
        }
        if !self.is_wayland {
            self.pointer = Some(PointerWatch::start(self.bridge.clone()));
        }
    }

    fn open_stream(&mut self, open: OpenScreen) {
        self.stream = None;
        let events = self.events.clone();
        self.stream = Some(Stream::start(self.bridge.clone(), self.shared.clone(), open, move || { let _ = events.send(Event::ScreenBroken); }));
        self.show(|s| s.screen = ScreenState::Fine);
    }

    fn share(&mut self) {
        if lock(&self.shown).screen == ScreenState::Asking {
            return;
        }
        log::note(log::Event::Screen(ScreenWord::Asking));
        self.show(|s| *s = Shown { screen: ScreenState::Asking, is_watch_only: false });
        (self.stream, self.input) = (None, None);
        let events = self.events.clone();
        self.desk.share(self.bridge.status().control, Box::new(move |event| { let _ = events.send(Event::Share(event)); }));
    }

    fn on_share(&mut self, event: ShareEvent) {
        let ShareEvent::Ready(Grant { fd, node, points, can_control }) = event else {
            (self.stream, self.input) = (None, None);
            return self.show(|s| s.screen = ScreenState::Missing);
        };
        let bridge = self.bridge.clone();
        self.open_stream(Box::new(move || CastScreen::open(fd, node, points, bridge).map(|s| Box::new(s) as _)));
        if can_control {
            self.input = Some(Box::new(DeskInput(self.desk.clone())));
        } else if self.bridge.status().control {
            self.only_watching();
        }
    }

    /// The browser shows that control is off, and the person sees why.
    fn only_watching(&mut self) {
        eprintln!("{}", texts::screen_only());
        self.bridge.set_control(false);
        self.clipboard = None;
        self.show(|s| s.is_watch_only = true);
    }
}
