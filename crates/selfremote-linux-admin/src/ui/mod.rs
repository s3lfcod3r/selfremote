//! The window: first the numbers and computers, then the screen of the other one.
mod assist;
mod chat;
mod console;
mod facts;
mod home;
#[allow(dead_code, reason = "shared with the help program")]
#[path = "../../../selfremote-linux/src/ui/icons.rs"]
mod icons;
mod ink;
mod live;
mod parts;
mod screen;
#[allow(dead_code, reason = "shared with the help program")]
#[path = "../../../selfremote-linux/src/ui/style.rs"]
mod style;

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::keyboard::{self, key::Named, Key};
use iced::widget::image::Handle;
use iced::window::{self, Id, UserAttention};
use iced::{event, mouse, Event, Size, Subscription, Task};
use tokio::sync::Notify;

use crate::bridge::{Core, Unlock};
use crate::desk::{Choice, Desk, Purpose};
use crate::log::{self, Problem};
use crate::logic::book::{self, Book};
use crate::logic::keyfile::{self, KeyFile};
use crate::logic::keyplan::{Special, Stroke};
use crate::logic::picture::Quality;
use crate::save::Saving;
use crate::session::{Ending, Session, Stage};
use crate::{store, texts, SHOULD_QUIT, SHOULD_SHOW};

const POLL: Duration = Duration::from_millis(250);
const LOOK_PAUSE: Duration = Duration::from_secs(15);
const CLIPBOARD_PAUSE: Duration = Duration::from_millis(500);
const DOUBLE_CLICK: Duration = Duration::from_millis(450);
const COPIED_TIME: Duration = Duration::from_secs(2);
const HOME_SIZE: Size = Size::new(560.0, 740.0);
const LIVE_SIZE: Size = Size::new(1280.0, 860.0);
const SMALLEST: Size = Size::new(480.0, 420.0);
const NUMBER_FIELD: &str = "number";
const NEW_NUMBER_FIELD: &str = "new-number";
const APP_ID: &str = "selfremote-admin";

static WAKE: Notify = Notify::const_new();

/// Any thread: something has changed. Many calls in a row count as one.
fn wake() { WAKE.notify_one(); }

/// The field counts the signs in front of the cursor, so the cursor stays behind when spaces were put in.
fn follow(field: &'static str, typed: &str, shown: &str) -> Task<Message> {
    if typed == shown { Task::none() } else { iced::widget::operation::move_cursor_to_end(field) }
}

/// What was possible before the window opens.
pub enum Start { NoServer, NoStorage, Ready { server: String, folder: PathBuf, core: Arc<Core> } }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Page { NoServer, NoStorage, Locked, Home, Calling, Live, Result { title: String, text: String } }

/// Who gets what is typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keyboard { Screen, Console, Chat }

#[derive(Clone, Debug)]
pub enum Message {
    Tick,
    Wake,
    Opened(Id),
    Scale(f32),
    Focused(bool),
    Dropped(PathBuf),
    NextField { back: bool },
    Close,
    SaveLog,
    CopyKey,
    Choose(Purpose),
    Path(String),
    UsePath,
    DropPath,
    Number(String),
    Connect,
    Call { number: String, name: String },
    Repeat,
    GoHome,
    Add(bool),
    NewName(String),
    NewNumber(String),
    SaveDevice,
    RemoveDevice(String),
    End,
    Sound(bool),
    FilesPane(bool),
    ConsolePane(bool),
    KeysPane(bool),
    FullScreen(bool),
    Press(Special),
    Quality(Quality),
    ScreenSize(Size),
    ConsoleSize(Size),
    Keyboard(Keyboard),
    Paste(Stroke),
    PasteNow(Stroke, Option<String>),
    Clipboard(Option<String>),
    AskFiles,
    FilesBack,
    Show(String),
    /// One click chooses, two open a folder.
    Pick { path: String, is_folder: bool },
    CancelJob(String),
    Type(String),
    ConsolePaste,
    ConsolePasteNow(Option<String>),
    CopyText(String),
    RestartConsole,
    Assist(assist::Act),
}

enum Answer { Choice(Purpose, Choice), Saved(Saving), Photo(Saving), Online(String) }

#[derive(Clone, Default)]
struct Answers(Arc<Mutex<Vec<Answer>>>);

impl Answers {
    fn add(&self, answer: Answer) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(answer);
        wake();
    }

    fn take(&self) -> Vec<Answer> { std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner)) }
}

/// The newest picture, ready to draw.
pub struct Shown { pub handle: Handle, pub picture: (u32, u32) }

/// A place typed in, where the desktop has no window for choosing.
pub struct Typed { pub purpose: Purpose, pub path: String, pub is_missing: bool }

pub struct App {
    pub page: Page,
    pub server: String,
    pub device_key: String,
    pub is_copied: bool,
    pub key_note: Option<&'static str>,
    pub number: String,
    pub book: Option<Book>,
    pub book_note: Option<&'static str>,
    pub online: Option<HashSet<String>>,
    pub is_adding: bool,
    pub new_name: String,
    pub new_number: String,
    pub call_name: String,
    pub typed: Option<Typed>,
    pub saving: Saving,
    pub is_dark: bool,
    pub logo: Handle,
    pub session: Option<Session>,
    pub shown: Option<Shown>,
    pub keyboard: Keyboard,
    pub has_keys_pane: bool,
    pub is_full_screen: bool,
    pub is_focused: bool,
    pub helping: assist::Helping,
    core: Option<Arc<Core>>,
    folder: PathBuf,
    desk: Option<Desk>,
    answers: Answers,
    window: Option<Id>,
    scale: f32,
    screen_size: Size,
    last_call: (String, String),
    copied_at: Option<Instant>,
    last_look: Option<Instant>,
    last_pick: Option<(String, Instant)>,
    last_clipboard: Instant,
    dropped: Vec<PathBuf>,
}

pub fn run(start: Start) -> iced::Result {
    let logo = image::load_from_memory(include_bytes!("../../../../apps/windows/Admin/Resources/AppIcon.png")).map(|i| i.into_rgba8()).unwrap_or_default();
    let (width, height) = logo.dimensions();
    let settings = window::Settings {
        size: HOME_SIZE,
        min_size: Some(SMALLEST),
        position: window::Position::Centered,
        icon: window::icon::from_rgba(logo.to_vec(), width, height).ok(),
        platform_specific: window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() },
        exit_on_close_request: false,
        ..Default::default()
    };
    let handle = Handle::from_rgba(width, height, logo.into_raw());
    // The window layer may call this more than once by its type; there is only one start.
    let start = Mutex::new(Some(start));
    let boot = move || App::new(start.lock().unwrap_or_else(PoisonError::into_inner).take().unwrap_or(Start::NoServer), handle.clone());
    let app = iced::application(boot, App::update, view)
        .title(App::title)
        .subscription(App::subscription)
        .style(|app: &App, _| iced::theme::Style { background_color: app.palette().card, text_color: app.palette().text })
        .theme(|app: &App| if app.is_dark { iced::Theme::Dark } else { iced::Theme::Light })
        .default_font(style::NORMAL)
        .window(settings);
    style::fonts().into_iter().fold(app, |app, font| app.font(font)).run()
}

fn view(app: &App) -> parts::Part<'_> {
    match (&app.page, &app.session) {
        (Page::Live, Some(session)) => live::view(app, session),
        _ => home::view(app),
    }
}

fn wakes() -> impl futures_util::Stream<Item = Message> {
    futures_util::stream::unfold((), |()| async {
        WAKE.notified().await;
        Some((Message::Wake, ()))
    })
}

impl App {
    fn new(start: Start, logo: Handle) -> Self {
        let mut app = Self {
            page: Page::NoServer, server: String::new(), device_key: String::new(), is_copied: false, key_note: None, number: String::new(), book: None, book_note: None,
            online: None, is_adding: false, new_name: String::new(), new_number: String::new(), call_name: String::new(), typed: None, saving: Saving::Idle, is_dark: true,
            logo, session: None, shown: None, keyboard: Keyboard::Screen, has_keys_pane: false, is_full_screen: false, is_focused: true, helping: Default::default(), core: None, folder: PathBuf::new(),
            desk: Desk::start(), answers: Answers::default(), window: None, scale: 1.0, screen_size: Size::ZERO, last_call: Default::default(), copied_at: None,
            last_look: None, last_pick: None, last_clipboard: Instant::now(), dropped: Vec::new(),
        };
        match start {
            Start::NoServer => {}
            Start::NoStorage => app.page = Page::NoStorage,
            Start::Ready { server, folder, core } => {
                app.book = Book::read(&folder.join(store::BOOK));
                app.book_note = app.book.is_none().then(texts::book_broken);
                (app.server, app.folder, app.device_key) = (server, folder, core.identity().0);
                app.core = Some(core);
                app.go_home();
            }
        }
        app
    }

    fn title(&self) -> String {
        match &self.session {
            Some(session) if self.page == Page::Live && !session.name.is_empty() => format!("{} – {}", session.name, texts::program_name()),
            _ => texts::program_name().into(),
        }
    }

    pub fn palette(&self) -> style::Palette { if self.is_dark { style::DARK } else { style::LIGHT } }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(POLL).map(|_| Message::Tick),
            Subscription::run(wakes),
            window::open_events().map(Message::Opened),
            event::listen_with(|event, status, _| match event {
                Event::Window(window::Event::Rescaled(scale)) => Some(Message::Scale(scale)),
                Event::Window(window::Event::CloseRequested) => Some(Message::Close),
                Event::Window(window::Event::Focused) => Some(Message::Focused(true)),
                Event::Window(window::Event::Unfocused) => Some(Message::Focused(false)),
                Event::Window(window::Event::FileDropped(path)) => Some(Message::Dropped(path)),
                Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Assist(assist::Act::Clicked)),
                Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::Tab), modifiers, .. }) if status == event::Status::Ignored =>
                    Some(Message::NextField { back: modifiers.shift() }),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let was_live = self.page == Page::Live;
        let task = self.handle(message);
        let is_live = self.page == Page::Live;
        if was_live == is_live { return task; }
        if let Some(desk) = &self.desk { desk.keep_awake(is_live); }
        (self.is_full_screen, self.has_keys_pane, self.keyboard, self.typed, self.saving) = (false, false, Keyboard::Screen, None, Saving::Idle);
        (self.shown, self.helping) = (None, Default::default());
        let size = if is_live { LIVE_SIZE } else { HOME_SIZE };
        Task::batch([task, self.on_window(|id| window::set_mode(id, window::Mode::Windowed).chain(window::resize(id, size)))])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => return self.tick(),
            Message::Wake => return self.look_around(),
            Message::Opened(id) => {
                self.window = Some(id);
                return window::scale_factor(id).map(Message::Scale);
            }
            Message::Scale(scale) => { self.scale = scale; self.tell_view(); }
            Message::Focused(is_focused) => self.is_focused = is_focused,
            Message::Dropped(path) => self.dropped.push(path),
            Message::NextField { back: true } => return iced::widget::operation::focus_previous(),
            Message::NextField { back: false } => return iced::widget::operation::focus_next(),
            Message::Close => return self.quit(),
            Message::SaveLog => self.save_log(),
            Message::CopyKey => {
                (self.is_copied, self.copied_at) = (true, Some(Instant::now()));
                return iced::clipboard::write(self.device_key.clone());
            }
            Message::Choose(purpose) => self.choose(purpose),
            Message::Path(path) => if let Some(typed) = &mut self.typed { (typed.path, typed.is_missing) = (path, false); },
            Message::UsePath => self.use_path(),
            Message::DropPath => self.typed = None,
            Message::Number(typed) => {
                self.number = book::shown(&typed);
                return follow(NUMBER_FIELD, &typed, &self.number);
            }
            Message::Connect => return self.connect(self.number.clone(), String::new()),
            Message::Call { number, name } => return self.connect(number, name),
            Message::Repeat => { let (number, name) = self.last_call.clone(); return self.connect(number, name); }
            Message::GoHome => self.go_home(),
            Message::Add(is_adding) => self.is_adding = is_adding,
            Message::NewName(name) => self.new_name = name,
            Message::NewNumber(typed) => {
                self.new_number = book::shown(&typed);
                return follow(NEW_NUMBER_FIELD, &typed, &self.new_number);
            }
            Message::SaveDevice => self.save_device(),
            Message::RemoveDevice(id) => if let Some(next) = self.book.as_ref().map(|b| b.removing(&id)) { self.keep(next); },
            Message::KeysPane(is_open) => self.has_keys_pane = is_open,
            Message::FullScreen(is_full) => {
                self.is_full_screen = is_full;
                let mode = if is_full { window::Mode::Fullscreen } else { window::Mode::Windowed };
                return self.on_window(|id| window::set_mode(id, mode));
            }
            Message::ScreenSize(size) => { self.screen_size = size; self.tell_view(); }
            Message::Keyboard(keyboard) => self.keyboard = keyboard,
            Message::Paste(stroke) => return iced::clipboard::read().map(move |text| Message::PasteNow(stroke, text)),
            Message::ConsolePaste => return iced::clipboard::read().map(Message::ConsolePasteNow),
            Message::Assist(act) => return self.act(act),
            Message::CopyText(text) => return iced::clipboard::write(text),
            other => return self.handle_live(other),
        }
        Task::none()
    }

    /// Everything that needs a session.
    fn handle_live(&mut self, message: Message) -> Task<Message> {
        let Some(session) = &mut self.session else { return Task::none() };
        match message {
            Message::End => { session.end(Ending::Person); return self.look_around(); }
            Message::Sound(is_on) => session.set_sound(is_on),
            Message::FilesPane(is_open) => if is_open { session.files.open() } else { session.files.close(); self.typed = None; },
            Message::ConsolePane(is_open) => {
                if is_open { session.terminal.open() } else { session.terminal.close() }
                self.keyboard = if is_open { Keyboard::Console } else { Keyboard::Screen };
            }
            Message::Press(key) => session.press(key),
            Message::Quality(quality) => session.set_quality(quality),
            Message::ConsoleSize(size) => session.terminal.resize(console::cells(size)),
            Message::PasteNow(stroke, text) => session.paste(text.as_deref(), stroke),
            Message::Clipboard(text) => if let Some(text) = text { session.saw_clipboard(&text); },
            Message::AskFiles => session.files.ask_for_places(),
            Message::FilesBack => session.files.go_back(),
            Message::Show(path) => session.files.show(&path),
            Message::Pick { path, is_folder } => {
                let is_second = self.last_pick.take().is_some_and(|(last, at)| last == path && at.elapsed() < DOUBLE_CLICK);
                if is_second && is_folder { session.files.show(&path); } else {
                    session.files.choose(&path);
                    self.last_pick = Some((path, Instant::now()));
                }
            }
            Message::CancelJob(id) => session.files.cancel(&id),
            Message::Type(text) => session.terminal.write(&text),
            Message::ConsolePasteNow(text) => if let Some(text) = text {
                let text = crate::logic::terminal_keys::paste(&text, session.terminal.screen.brackets_paste);
                session.terminal.write(&text);
            },
            Message::RestartConsole => session.terminal.start(),
            _ => {}
        }
        Task::none()
    }

    fn on_window(&self, action: impl FnOnce(Id) -> Task<Message>) -> Task<Message> { self.window.map_or_else(Task::none, action) }

    fn tick(&mut self) -> Task<Message> {
        if SHOULD_QUIT.load(Ordering::Acquire) { return self.quit(); }
        self.is_dark = self.desk.as_ref().is_none_or(Desk::is_dark);
        if self.copied_at.is_some_and(|at| at.elapsed() > COPIED_TIME) { (self.is_copied, self.copied_at) = (false, None); }
        self.take_dropped();
        if self.page == Page::Home && self.last_look.is_none_or(|at| at.elapsed() > LOOK_PAUSE && self.is_focused) { self.look(); }
        let mut tasks = vec![self.look_around()];
        if self.session.as_ref().is_some_and(Session::wants_clipboard) && self.last_clipboard.elapsed() >= CLIPBOARD_PAUSE {
            self.last_clipboard = Instant::now();
            tasks.push(iced::clipboard::read().map(Message::Clipboard));
        }
        if SHOULD_SHOW.swap(false, Ordering::AcqRel) {
            tasks.push(self.on_window(|id| Task::batch([
                window::minimize(id, false), window::gain_focus(id), window::request_user_attention(id, Some(UserAttention::Informational)),
            ])));
        }
        Task::batch(tasks)
    }

    /// Takes over what other threads have brought.
    fn look_around(&mut self) -> Task<Message> {
        for answer in self.answers.take() {
            match answer {
                Answer::Saved(saving) => self.saving = saving,
                Answer::Photo(saving) => self.helping.photo_saved(saving),
                Answer::Online(answer) => if let Some(online) = book::online(&answer) { self.online = Some(online); },
                Answer::Choice(purpose, Choice::Picked(places)) => self.use_places(purpose, places),
                Answer::Choice(_, Choice::Cancelled) => {}
                Answer::Choice(purpose, Choice::Impossible) => self.typed = Some(Typed { purpose, path: String::new(), is_missing: false }),
            }
        }
        let Some(session) = &mut self.session else { return Task::none() };
        let copied = session.advance(Instant::now());
        // After a restart the computer has another number.
        self.last_call.0.clone_from(&session.number);
        if let Some(ending) = session.ending() {
            self.session = None;
            self.finish(ending);
            return Task::none();
        }
        match session.stage {
            Stage::Open => self.page = Page::Live,
            Stage::Returning => self.page = Page::Calling,
            _ => {}
        }
        if let Some(picture) = session.take_picture() {
            (session.picture_size, session.has_picture) = (picture.picture, true);
            self.shown = Some(Shown { handle: Handle::from_rgba(picture.size.0, picture.size.1, picture.pixels), picture: picture.picture });
        }
        self.follow_session();
        Task::batch(copied.into_iter().map(iced::clipboard::write))
    }

    fn tell_view(&self) {
        if let Some(session) = &self.session { session.set_view((self.screen_size.width * self.scale, self.screen_size.height * self.scale)); }
    }

    fn go_home(&mut self) {
        let is_unlocked = self.core.as_ref().is_some_and(|core| core.identity().1);
        (self.page, self.saving, self.typed) = (if is_unlocked { Page::Home } else { Page::Locked }, Saving::Idle, None);
        self.look();
    }

    // Unlocking

    fn choose(&mut self, purpose: Purpose) {
        self.typed = None;
        let answers = self.answers.clone();
        match &self.desk {
            Some(desk) => desk.choose(purpose, move |choice| answers.add(Answer::Choice(purpose, choice))),
            None => answers.add(Answer::Choice(purpose, Choice::Impossible)),
        }
    }

    fn use_path(&mut self) {
        let Some(typed) = &mut self.typed else { return };
        let path = match (typed.path.trim().strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
            _ => PathBuf::from(typed.path.trim()),
        };
        let needs_folder = matches!(typed.purpose, Purpose::SendFolder | Purpose::Fetch);
        if !path.is_absolute() || !(if needs_folder { path.is_dir() } else { path.is_file() }) {
            typed.is_missing = true;
            return;
        }
        let purpose = typed.purpose;
        self.typed = None;
        self.use_places(purpose, vec![path]);
    }

    fn use_places(&mut self, purpose: Purpose, places: Vec<PathBuf>) {
        match (purpose, &self.session) {
            (Purpose::Key, _) => if let Some(file) = places.first() { self.unlock(file); },
            (Purpose::SendFiles | Purpose::SendFolder, Some(session)) => { session.files.send(places); }
            (Purpose::Fetch, Some(session)) => if let Some(folder) = places.into_iter().next() { session.files.fetch_chosen(folder); },
            _ => {}
        }
    }

    fn take_dropped(&mut self) {
        let dropped = std::mem::take(&mut self.dropped);
        if dropped.is_empty() { return; }
        match (&self.page, &self.session) {
            (Page::Locked, _) => self.unlock(&dropped[0]),
            (Page::Live, Some(session)) if session.files.view().is_open => { session.files.send(dropped); }
            _ => {}
        }
    }

    fn unlock(&mut self, file: &Path) {
        let Some(core) = self.core.clone().filter(|_| self.page == Page::Locked) else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        let refused = match read_little(file).map_or(KeyFile::NotAKey, |bytes| keyfile::judge(&bytes, &self.device_key, now)) {
            KeyFile::NotAKey => Some((texts::key_not_a_key(), 1)),
            KeyFile::Expired => Some((texts::key_expired(), 2)),
            KeyFile::OtherDevice => Some((texts::key_other_device(), 3)),
            // From here on the core decides: only it knows whether the signature is genuine.
            KeyFile::Plausible => match core.unlock(file) {
                Unlock::Done if core.identity().1 => None,
                Unlock::NotSaved => Some((texts::key_not_saved(), 5)),
                _ => Some((texts::key_foreign(), 4)),
            },
        };
        self.key_note = refused.map(|r| r.0);
        match refused {
            Some((_, code)) => log::problem(Problem::Key, code),
            None => { log::note(log::Event::KeySaved); store::protect(&self.folder); self.go_home(); }
        }
    }

    // My computers

    fn save_device(&mut self) {
        let id = uuid::Uuid::new_v4().to_string();
        let Some(next) = self.book.as_ref().and_then(|b| b.saving(&self.new_name, &self.new_number, &id)) else { return };
        if self.keep(next) {
            (self.new_name, self.new_number, self.is_adding) = (String::new(), String::new(), false);
            self.look();
        }
    }

    fn keep(&mut self, next: Book) -> bool {
        if let Err(error) = next.write(&self.folder.join(store::BOOK)) {
            log::problem(Problem::Storage, error.raw_os_error().unwrap_or(0));
            self.book_note = Some(texts::book_not_saved());
            return false;
        }
        (self.book, self.book_note) = (Some(next), None);
        true
    }

    fn look(&mut self) {
        self.last_look = Some(Instant::now());
        let (Some(core), Some(book), Page::Home) = (&self.core, &self.book, &self.page) else { return };
        if !book.devices().is_empty() {
            let answers = self.answers.clone();
            core.probe(&book.query(), move |answer| answers.add(Answer::Online(answer)));
        }
    }

    // Sessions

    fn connect(&mut self, number: String, name: String) -> Task<Message> {
        let number = book::digits(&number);
        let Some(core) = self.core.clone().filter(|c| c.identity().1) else { self.go_home(); return Task::none() };
        if self.session.is_some() || !book::is_complete(&number) { return Task::none(); }
        let name = if name.is_empty() { self.book.as_ref().and_then(|b| b.name_of(&number)).unwrap_or("").to_string() } else { name };
        self.last_call = (number.clone(), name.clone());
        self.call_name = if name.is_empty() { book::shown(&number) } else { name.clone() };
        (self.saving, self.shown) = (Saving::Idle, None);
        self.session = Session::start(core, number, name, wake);
        if self.session.is_none() {
            self.page = Page::Result { title: texts::ended_title().into(), text: texts::picture_trouble().into() };
            return Task::none();
        }
        self.page = Page::Calling;
        self.look_around()
    }

    fn finish(&mut self, ending: Ending) {
        match ending {
            Ending::Person => self.go_home(),
            Ending::OtherPerson => self.page = Page::Result { title: texts::ended_title().into(), text: texts::other_ended_text().into() },
            Ending::Lost => self.page = Page::Result { title: texts::ended_title().into(), text: texts::lost_text().into() },
            Ending::NotBack => self.page = Page::Result { title: texts::not_back_title().into(), text: texts::not_back().into() },
            Ending::Refused(refusal) => {
                let (title, text) = texts::refusal(refusal);
                self.page = Page::Result { title, text };
            }
        }
    }

    fn save_log(&mut self) {
        let Some(desk) = self.desk.as_ref().filter(|_| self.saving != Saving::Asking) else { return };
        self.saving = Saving::Asking;
        let answers = self.answers.clone();
        desk.save_log(move |saving| answers.add(Answer::Saved(saving)));
    }

    fn quit(&mut self) -> Task<Message> {
        self.session = None;
        if let Some(desk) = self.desk.take() { desk.quit(); }
        iced::exit()
    }
}

fn read_little(file: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(file).ok()?.take(keyfile::MOST_BYTES as u64 + 1).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}
