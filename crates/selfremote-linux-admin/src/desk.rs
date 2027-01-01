//! Everything the desktop offers over D-Bus: choosing files, dark or light, keeping the screen on. One thread of its own.
use std::io::{Cursor, Write};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use ashpd::desktop::file_chooser::SelectedFiles;
use ashpd::desktop::ResponseError;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::comfort::{follow_colors, Awake};
use crate::log::{self, Problem};
use crate::logic::assist::photo_name;
use crate::save::{self, Saving};
use crate::system::Moment;
use crate::texts;
use crate::video::Picture;

const STOP_PATIENCE: Duration = Duration::from_secs(1);

/// What a file or folder is chosen for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose { Key, SendFiles, SendFolder, Fetch }

pub enum Choice { Picked(Vec<PathBuf>), Cancelled, /** there is no window for it on this computer */ Impossible }

type Tell<T> = Box<dyn FnOnce(T) + Send>;
enum Command { Awake(bool), Choose(Purpose, Tell<Choice>), Save(Tell<Saving>), SavePhoto(Picture, Tell<Saving>), Quit(mpsc::Sender<()>) }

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

    pub fn is_dark(&self) -> bool { self.is_dark.load(Ordering::Relaxed) }
    pub fn keep_awake(&self, is_on: bool) { let _ = self.commands.send(Command::Awake(is_on)); }
    pub fn save_log(&self, tell: impl FnOnce(Saving) + Send + 'static) { let _ = self.commands.send(Command::Save(Box::new(tell))); }

    pub fn save_photo(&self, picture: Picture, tell: impl FnOnce(Saving) + Send + 'static) {
        let _ = self.commands.send(Command::SavePhoto(picture, Box::new(tell)));
    }

    pub fn choose(&self, purpose: Purpose, tell: impl FnOnce(Choice) + Send + 'static) {
        let _ = self.commands.send(Command::Choose(purpose, Box::new(tell)));
    }

    /// Ends everything and waits until the desktop knows.
    pub fn quit(&self) {
        let (done, wait) = mpsc::channel();
        if self.commands.send(Command::Quit(done)).is_ok() {
            let _ = wait.recv_timeout(STOP_PATIENCE);
        }
    }
}

async fn run(mut commands: UnboundedReceiver<Command>) {
    let mut awake = None;
    while let Some(command) = commands.recv().await {
        match command {
            Command::Awake(true) => if awake.is_none() { awake = Awake::start().await.ok() },
            Command::Awake(false) => if let Some(awake) = awake.take() { awake.stop().await },
            // The person may take a while, everything else goes on.
            Command::Choose(purpose, tell) => { tokio::task::spawn_local(async move { tell(choose(purpose).await) }); }
            Command::Save(tell) => { tokio::task::spawn_local(async move { tell(save::save().await) }); }
            Command::SavePhoto(picture, tell) => { tokio::task::spawn_local(async move { tell(save_photo(picture).await) }); }
            Command::Quit(done) => {
                if let Some(awake) = awake.take() { awake.stop().await; }
                let _ = done.send(());
            }
        }
    }
}

async fn save_photo(picture: Picture) -> Saving {
    let name = photo_name(&Moment::now().stamp());
    let Ok(Some(png)) = tokio::task::spawn_blocking(move || png(picture)).await else {
        log::problem(Problem::Save, 0);
        return Saving::Failed;
    };
    save::keep(texts::photo(), &name, |mut file| {
        file.write_all(&png)?;
        file.sync_all()
    }).await
}

fn png(picture: Picture) -> Option<Vec<u8>> {
    let all = image::RgbaImage::from_raw(picture.size.0, picture.size.1, picture.pixels)?;
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(all).into_rgb8().write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

async fn choose(purpose: Purpose) -> Choice {
    match ask(purpose).await {
        Ok(places) if places.is_empty() => Choice::Cancelled,
        Ok(places) => Choice::Picked(places),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Choice::Cancelled,
        Err(error) => {
            log::problem(Problem::Dialog, log::portal_code(&error));
            Choice::Impossible
        }
    }
}

async fn ask(purpose: Purpose) -> Result<Vec<PathBuf>, ashpd::Error> {
    let title = match purpose {
        Purpose::Key => texts::choose_file(),
        Purpose::SendFiles => texts::send_files(),
        Purpose::SendFolder => texts::send_folder(),
        Purpose::Fetch => texts::fetch_to(),
    };
    let request = SelectedFiles::open_file().title(title).modal(true).multiple(purpose == Purpose::SendFiles)
        .directory(matches!(purpose, Purpose::SendFolder | Purpose::Fetch));
    Ok(request.send().await?.response()?.uris().iter().filter_map(|u| u.to_file_path().ok()).collect())
}
