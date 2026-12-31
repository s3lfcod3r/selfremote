//! The window: connects it with the session, a few times a second.
mod icons;
mod place;
mod style;
mod view;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::window::{self, Id, Level, UserAttention};
use iced::{event, Event, Point, Size, Subscription, Task};

use crate::bridge::{Network, Phase, Status, Tool};
use crate::desk::Desk;
use crate::session::{Session, Shown};
use crate::voice::VoiceState;
use crate::{texts, SHOULD_QUIT, SHOULD_SHOW};
use place::Place;

const POLL: Duration = Duration::from_millis(250);
/// Short interruptions happen, for example when the computer wakes up.
const CONNECT_PATIENCE: Duration = Duration::from_secs(12);
pub const FULL_WIDTH: f32 = 432.0;
pub const SMALL_WIDTH: f32 = 200.0;
const FIRST_HEIGHT: f32 = 620.0;
const COFFEE_PAGE: &str = "https://ko-fi.com/s3lfcod3r";
const APP_ID: &str = "selfremote-hilfe";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum View { Connecting, Ready, Asking, Running, Ended, Declined, Offline, Refused, NoServer, Failed }

#[derive(Clone, PartialEq, Debug)]
pub enum Message {
    Tick,
    Fit(Size),
    Resized(Size),
    Moved(Point),
    Scale(f32),
    Opened(Id),
    Grip(bool),
    Drag,
    Minimize,
    Close,
    Copy,
    Choose { control: bool },
    Answer(bool),
    SetControl(bool),
    SetMicrophone(bool),
    AnswerTool(bool),
    Block(Tool),
    ShowScreen,
    End,
    Fold(bool),
    Restart,
    Coffee,
    NextFocus { back: bool },
    Activate,
}

pub struct App {
    pub server: String,
    pub view: View,
    pub number: String,
    pub status: Status,
    pub shown: Shown,
    pub voice: VoiceState,
    pub elapsed: Duration,
    pub is_small: bool,
    pub is_copied: bool,
    pub wants_control: bool,
    pub focus: Option<Message>,
    pub is_dark: bool,
    pub logo: iced::widget::image::Handle,
    desk: Option<Desk>,
    session: Option<Session>,
    connecting: Instant,
    running: Option<Instant>,
    is_declined: bool,
    is_gripped: bool,
    window: Option<Id>,
    place: Place,
}

/// `server`: None when the program does not know who it belongs to.
pub fn run(server: Option<String>) -> iced::Result {
    let logo = image::load_from_memory(include_bytes!("../../../../apps/windows/Admin/Resources/AppIcon.png")).map(|i| i.into_rgba8()).unwrap_or_default();
    let (width, height) = logo.dimensions();
    let settings = window::Settings {
        size: Size::new(FULL_WIDTH, FIRST_HEIGHT),
        position: window::Position::Centered,
        resizable: false,
        decorations: false,
        icon: window::icon::from_rgba(logo.to_vec(), width, height).ok(),
        platform_specific: window::settings::PlatformSpecific { application_id: APP_ID.into(), ..Default::default() },
        exit_on_close_request: false,
        ..Default::default()
    };
    let handle = iced::widget::image::Handle::from_rgba(width, height, logo.into_raw());
    let app = iced::application(move || App::new(server.clone(), handle.clone()), App::update, view::view)
        .title(|_: &App| texts::program_name().to_string())
        .subscription(App::subscription)
        .style(|app: &App, _| iced::theme::Style { background_color: app.palette().card, text_color: app.palette().text })
        .theme(|app: &App| if app.is_dark { iced::Theme::Dark } else { iced::Theme::Light })
        .default_font(style::NORMAL)
        .window(settings);
    style::fonts().into_iter().fold(app, |app, font| app.font(font)).run()
}

impl App {
    fn new(server: Option<String>, logo: iced::widget::image::Handle) -> Self {
        let mut app = Self {
            view: if server.is_some() { View::Connecting } else { View::NoServer },
            server: server.unwrap_or_default(), number: String::new(), status: Status::default(), shown: Shown::default(), voice: VoiceState::Quiet,
            elapsed: Duration::ZERO, is_small: false, is_copied: false, wants_control: true, focus: None, is_dark: true, logo,
            desk: Desk::start(), session: None, connecting: Instant::now(), running: None, is_declined: false, is_gripped: false, window: None, place: Place::default(),
        };
        if app.view == View::Connecting {
            app.start();
        }
        app
    }

    pub fn palette(&self) -> style::Palette {
        if self.is_dark { style::DARK } else { style::LIGHT }
    }

    /// A new number. The old session is gone before.
    fn start(&mut self) {
        self.session = None;
        (self.is_declined, self.running, self.elapsed, self.connecting) = (false, None, Duration::ZERO, Instant::now());
        self.status = Status::default();
        self.session = self.desk.as_ref().and_then(Session::start);
        self.view = if self.session.is_some() { View::Connecting } else { View::Failed };
    }

    fn finish(&mut self) {
        self.session = None;
        self.view = if self.is_declined { View::Declined } else { View::Ended };
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(POLL).map(|_| Message::Tick),
            window::open_events().map(Message::Opened),
            event::listen_with(|event, status, _| match event {
                Event::Window(window::Event::Moved(to)) => Some(Message::Moved(to)),
                Event::Window(window::Event::Resized(to)) => Some(Message::Resized(to)),
                Event::Window(window::Event::Rescaled(scale)) => Some(Message::Scale(scale)),
                Event::Window(window::Event::CloseRequested) => Some(Message::Close),
                Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, repeat: false, .. }) if status == event::Status::Ignored => match key {
                    Key::Named(Named::Tab) => Some(Message::NextFocus { back: modifiers.shift() }),
                    Key::Named(Named::Enter | Named::Space) => Some(Message::Activate),
                    _ => None,
                },
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let (view, question) = (self.view, self.status.question);
        let task = self.handle(message);
        let mut tasks = vec![task];
        if self.view != view {
            tasks.push(self.enter(view));
        }
        if self.view == View::Running && self.status.question.is_some() && self.status.question != question {
            // The core blocks mouse and keyboard from afar now, and would block their release as well.
            if let Some(session) = &self.session { session.on_question(); }
            (self.is_small, self.focus) = (false, None);
            tasks.push(self.call_attention());
        }
        Task::batch(tasks)
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => return self.tick(),
            Message::Opened(id) => {
                self.window = Some(id);
                return window::scale_factor(id).map(Message::Scale);
            }
            Message::Scale(scale) => self.place.scale = scale,
            Message::Moved(to) => self.place.moved(to),
            Message::Fit(size) => if let Some(id) = self.window { return self.place.fit(id, size) },
            Message::Resized(to) => if let Some(id) = self.window { return self.place.resized(id, to) },
            Message::Grip(is_gripped) => self.is_gripped = is_gripped,
            Message::Drag => if std::mem::take(&mut self.is_gripped) { return self.on_window(window::drag) },
            Message::Minimize => return self.on_window(|id| window::minimize(id, true)),
            Message::Close => return self.quit(),
            Message::Copy => {
                self.is_copied = true;
                return iced::clipboard::write(view::spaced(&self.number));
            }
            Message::Choose { control } => self.wants_control = control,
            Message::Answer(allow) => {
                if self.session.as_ref().is_some_and(|s| s.answer(allow, self.wants_control)) { self.is_declined = !allow }
                return self.tick();
            }
            Message::SetControl(allowed) => if let Some(s) = &self.session { s.set_control(allowed); return self.tick() },
            Message::SetMicrophone(is_on) => if let Some(s) = &self.session { s.set_microphone(is_on); return self.tick() },
            Message::AnswerTool(allowed) => if let (Some(s), Some(tool)) = (&self.session, self.status.question) { s.set_tool(tool, allowed); return self.tick() },
            Message::Block(tool) => if let Some(s) = &self.session { s.set_tool(tool, false); return self.tick() },
            Message::ShowScreen => if let Some(s) = &self.session { s.show_screen() },
            Message::End => self.finish(),
            Message::Fold(is_small) => (self.is_small, self.focus) = (is_small, None),
            Message::Restart => self.start(),
            Message::Coffee => open_page(COFFEE_PAGE),
            Message::NextFocus { back } => self.move_focus(back),
            Message::Activate => if let Some(focused) = self.focus.clone() { return self.handle(focused) },
        }
        Task::none()
    }

    fn on_window(&self, action: impl FnOnce(Id) -> Task<Message>) -> Task<Message> {
        self.window.map_or_else(Task::none, action)
    }

    fn tick(&mut self) -> Task<Message> {
        if SHOULD_QUIT.load(Ordering::Acquire) {
            return self.quit();
        }
        self.is_dark = self.desk.as_ref().is_none_or(Desk::is_dark);
        self.look_at_session();
        if SHOULD_SHOW.swap(false, Ordering::AcqRel) { self.call_attention() } else { Task::none() }
    }

    fn look_at_session(&mut self) {
        let Some(session) = &self.session else { return };
        self.status = session.status();
        match self.status.phase {
            Phase::Asking => self.view = View::Asking,
            Phase::Running => {
                self.view = View::Running;
                self.elapsed = self.running.get_or_insert_with(Instant::now).elapsed();
                (self.shown, self.voice) = (session.shown(), session.voice_state());
            }
            Phase::Over => self.finish(),
            Phase::Ready if self.status.network == Network::Reachable => {
                self.connecting = Instant::now();
                self.number = session.number();
                self.view = View::Ready;
            }
            Phase::Ready if self.connecting.elapsed() < CONNECT_PATIENCE => self.view = View::Connecting,
            Phase::Ready => self.view = if self.status.network == Network::Refused { View::Refused } else { View::Offline },
        }
    }

    /// Moves the window where the person expects it: in front for a question, into the corner during a session.
    fn enter(&mut self, before: View) -> Task<Message> {
        (self.is_small, self.focus, self.is_copied) = (false, None, false);
        let is_live = self.view == View::Running;
        if is_live {
            self.place.go_to_corner();
        } else if before == View::Running {
            self.place.go_to_middle();
        }
        let level = if is_live || self.view == View::Asking { Level::AlwaysOnTop } else { Level::Normal };
        let level = self.on_window(|id| window::set_level(id, level));
        if self.view != View::Asking {
            return level;
        }
        self.wants_control = true;
        Task::batch([level, self.call_attention()])
    }

    /// No button has the focus: someone who is typing must not allow access by pressing Enter.
    fn call_attention(&mut self) -> Task<Message> {
        self.focus = None;
        self.on_window(|id| Task::batch([
            window::minimize(id, false), window::gain_focus(id), window::request_user_attention(id, Some(UserAttention::Critical)),
        ]))
    }

    /// What Tab reaches, from top to bottom.
    fn focusable(&self) -> Vec<Message> {
        match self.view {
            View::Ready => vec![Message::Copy],
            View::Asking => vec![Message::Choose { control: true }, Message::Choose { control: false }, Message::Answer(false), Message::Answer(true)],
            View::Running if self.is_small => vec![Message::Fold(false)],
            View::Running if self.status.question.is_some() => vec![Message::End, Message::AnswerTool(false), Message::AnswerTool(true)],
            View::Running => {
                let mut all = vec![Message::End, Message::Fold(true), Message::SetControl(!self.status.control), Message::SetMicrophone(self.voice != VoiceState::On)];
                if self.status.files_allowed { all.push(Message::Block(Tool::Files)) }
                if self.status.terminal_allowed { all.push(Message::Block(Tool::Terminal)) }
                all
            }
            View::Ended => vec![Message::Restart, Message::Coffee],
            View::Declined | View::Offline | View::Refused => vec![Message::Restart],
            View::NoServer | View::Failed => vec![Message::Close],
            View::Connecting => vec![],
        }
    }

    fn move_focus(&mut self, back: bool) {
        let all = self.focusable();
        let Some(last) = all.len().checked_sub(1) else { return };
        let now = self.focus.as_ref().and_then(|f| all.iter().position(|m| m == f));
        let next = match (now, back) {
            (None, false) => 0,
            (None, true) | (Some(0), true) => last,
            (Some(i), true) => i - 1,
            (Some(i), false) => if i == last { 0 } else { i + 1 },
        };
        self.focus = all.into_iter().nth(next);
    }

    fn quit(&mut self) -> Task<Message> {
        self.session = None;
        if let Some(desk) = self.desk.take() {
            desk.quit();
        }
        iced::exit()
    }
}

fn open_page(address: &str) {
    let opened = std::process::Command::new("xdg-open").arg(address)
        .env_remove("LD_LIBRARY_PATH").stdin(std::process::Stdio::null()).spawn();
    match opened {
        // Waited for, so that no dead process stays in the list.
        Ok(mut child) => { std::thread::spawn(move || child.wait()); }
        Err(error) => eprintln!("cannot open {address}: {error}"),
    }
}
