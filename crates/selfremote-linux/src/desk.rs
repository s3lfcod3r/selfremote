//! Everything the desktop offers over D-Bus: sharing the screen under Wayland, dark or light, and
//! keeping the screen on. Runs in one thread of its own.
use std::mem::ManuallyDrop;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use zbus::zvariant::OwnedObjectPath;

use crate::input::{Action, Injector};
use crate::save::{self, Saving};
use crate::share;

const STOP_PATIENCE: Duration = Duration::from_secs(1);

/// A screen the person has picked.
pub struct Grant { pub fd: OwnedFd, pub node: u32, pub points: Option<(u32, u32)>, pub can_control: bool }

pub enum ShareEvent { Ready(Grant), Failed, /** stopped from the panel of the desktop */ Ended }

pub type Tell = Box<dyn Fn(ShareEvent) + Send>;

enum Command { Awake(bool), Share { control: bool, tell: Tell }, Unshare, Input(ShareInput), Save(Report), Quit(mpsc::Sender<()>) }

pub type Report = Box<dyn Fn(Saving) + Send>;

pub enum ShareInput { Do(Action), ReleaseAll }

#[derive(Clone)]
pub struct Desk { commands: UnboundedSender<Command>, is_dark: Arc<AtomicBool> }

impl Desk {
    pub fn start() -> Option<Self> {
        let (commands, receiver) = unbounded_channel();
        let is_dark = Arc::new(AtomicBool::new(true));
        let shared = is_dark.clone();
        std::thread::Builder::new().name("desktop".into()).spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            // Never taken down: open connections to the desktop crash the program when their runtime goes first.
            let runtime = ManuallyDrop::new(runtime);
            let local = ManuallyDrop::new(tokio::task::LocalSet::new());
            local.spawn_local(follow_colors(shared));
            local.block_on(&runtime, run(receiver));
        }).ok()?;
        Some(Self { commands, is_dark })
    }

    /// False after its thread has crashed.
    pub fn is_alive(&self) -> bool {
        !self.commands.is_closed()
    }

    pub fn is_dark(&self) -> bool {
        self.is_dark.load(Ordering::Relaxed)
    }

    pub fn keep_awake(&self, is_on: bool) {
        let _ = self.commands.send(Command::Awake(is_on));
    }

    /// Lets the desktop ask which screen to show. `tell` hears what comes of it.
    pub fn share(&self, control: bool, tell: Tell) {
        let _ = self.commands.send(Command::Share { control, tell });
    }

    /// Asks where the log should go and writes it.
    pub fn save_log(&self, report: Report) {
        let _ = self.commands.send(Command::Save(report));
    }

    pub fn unshare(&self) {
        let _ = self.commands.send(Command::Unshare);
    }

    /// Ends everything and waits until the desktop knows.
    pub fn quit(&self) {
        let (done, wait) = mpsc::channel();
        if self.commands.send(Command::Quit(done)).is_ok() {
            let _ = wait.recv_timeout(STOP_PATIENCE);
        }
    }
}

/// Input through the shared screen.
pub struct DeskInput(pub Desk);

impl Injector for DeskInput {
    fn inject(&mut self, action: Action) {
        let _ = self.0.commands.send(Command::Input(ShareInput::Do(action)));
    }

    fn release_all(&mut self) {
        let _ = self.0.commands.send(Command::Input(ShareInput::ReleaseAll));
    }
}

async fn run(mut commands: UnboundedReceiver<Command>) {
    let mut awake = None;
    let mut sharing: Option<(UnboundedSender<ShareInput>, tokio::task::JoinHandle<()>)> = None;
    while let Some(command) = commands.recv().await {
        match command {
            Command::Awake(true) if awake.is_none() => awake = Awake::start().await.ok(),
            Command::Awake(true) => {}
            Command::Awake(false) => if let Some(awake) = awake.take() { awake.stop().await },
            Command::Share { control, tell } => {
                end(sharing.take()).await;
                let (sender, receiver) = unbounded_channel();
                sharing = Some((sender, tokio::task::spawn_local(share::run(control, receiver, tell))));
            }
            Command::Unshare => end(sharing.take()).await,
            Command::Input(input) => if let Some((sender, _)) = &sharing { let _ = sender.send(input); },
            // The person may take a while, everything else goes on.
            Command::Save(report) => { tokio::task::spawn_local(async move { report(save::save().await) }); }
            Command::Quit(done) => {
                end(sharing.take()).await;
                if let Some(awake) = awake.take() {
                    awake.stop().await;
                }
                let _ = done.send(());
            }
        }
    }
}

/// Without its sender the task closes the session with the desktop.
async fn end(sharing: Option<(UnboundedSender<ShareInput>, tokio::task::JoinHandle<()>)>) {
    if let Some((sender, task)) = sharing {
        drop(sender);
        let _ = tokio::time::timeout(STOP_PATIENCE, task).await;
    }
}

async fn follow_colors(is_dark: Arc<AtomicBool>) {
    let Ok(settings) = Settings::new().await else { return };
    let Ok(now) = settings.color_scheme().await else { return };
    let show = |scheme| is_dark.store(scheme == ColorScheme::PreferDark, Ordering::Relaxed);
    show(now);
    let Ok(changes) = settings.receive_color_scheme_changed().await else { return };
    let mut changes = std::pin::pin!(changes);
    while let Some(scheme) = changes.next().await {
        show(scheme);
    }
}

/// The screen must not lock while somebody helps.
struct Awake { bus: zbus::Connection, cookie: u32 }

const SAVER: (&str, &str, &str) = ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver");

impl Awake {
    async fn start() -> zbus::Result<Self> {
        let bus = zbus::Connection::session().await?;
        let path = OwnedObjectPath::try_from(SAVER.1).map_err(zbus::Error::from)?;
        let cookie = bus.call_method(Some(SAVER.0), &path, Some(SAVER.2), "Inhibit", &("SelfRemote", crate::texts::running()))
            .await?.body().deserialize()?;
        Ok(Self { bus, cookie })
    }

    async fn stop(self) {
        let _ = self.bus.call_method(Some(SAVER.0), SAVER.1, Some(SAVER.2), "UnInhibit", &self.cookie).await;
    }
}
