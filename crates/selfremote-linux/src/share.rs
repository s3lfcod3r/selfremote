//! One shared screen under Wayland: the desktop asks the person, gives the picture and takes the input.
//! Follows the portal code of OpenUU (MIT), see LICENSE, but never keeps a permission for later.
use ashpd::desktop::remote_desktop::{Axis, DeviceType, KeyState, RemoteDesktop};
use ashpd::desktop::screencast::{CursorMode, Screencast, SourceType, Stream};
use ashpd::desktop::{PersistMode, Session};
use futures_util::StreamExt;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::desk::{Grant, ShareEvent, ShareInput, Tell};
use crate::input::{Action, Press};
use crate::keys;
use crate::log::{self, portal_code, Event, Problem, ScreenWord};

const BUTTONS: [i32; 3] = [0x110, 0x111, 0x112]; // left, right, middle

type Result<T> = std::result::Result<T, ashpd::Error>;

/// A desktop without remote control can still show its screen.
enum Open {
    Control(RemoteDesktop<'static>, Session<'static, RemoteDesktop<'static>>),
    Watch(Session<'static, Screencast<'static>>),
}

impl Open {
    async fn new(cast: &Screencast<'static>, control: bool) -> Result<Self> {
        if control {
            match open_control().await {
                Ok(open) => return Ok(open),
                Err(error) => {
                    eprintln!("sharing: no remote control: {error}");
                    log::problem(Problem::Portal, portal_code(&error));
                }
            }
        }
        Ok(Self::Watch(cast.create_session().await?))
    }

    async fn close(&self) {
        let _ = match self {
            Self::Control(_, session) => session.close().await,
            Self::Watch(session) => session.close().await,
        };
    }

    /// Waits until the desktop or the person in front of it ends the session.
    async fn wait_for_end(&self) {
        async fn wait(closed: Result<impl futures_util::Stream<Item = ()>>) {
            match closed {
                Ok(closed) => { std::pin::pin!(closed).next().await; }
                Err(_) => std::future::pending().await,
            }
        }
        match self {
            Self::Control(_, session) => wait(session.receive_closed().await).await,
            Self::Watch(session) => wait(session.receive_closed().await).await,
        }
    }

    async fn start(&self, cast: &Screencast<'static>) -> Result<Grant> {
        let pointer = match cast.available_cursor_modes().await {
            Ok(modes) if modes.contains(CursorMode::Metadata) => CursorMode::Metadata,
            _ => CursorMode::Embedded,
        };
        let source = SourceType::Monitor.into();
        let (streams, can_control, fd) = match self {
            Self::Control(remote, session) => {
                cast.select_sources(session, pointer, source, false, None, PersistMode::DoNot).await?.response()?;
                let picked = remote.start(session, None).await?.response()?;
                let can_control = picked.devices().contains(DeviceType::Pointer);
                (picked.streams().map(<[Stream]>::to_vec).unwrap_or_default(), can_control, cast.open_pipe_wire_remote(session).await?)
            }
            Self::Watch(session) => {
                cast.select_sources(session, pointer, source, false, None, PersistMode::DoNot).await?.response()?;
                let picked = cast.start(session, None).await?.response()?;
                (picked.streams().to_vec(), false, cast.open_pipe_wire_remote(session).await?)
            }
        };
        let stream = streams.first().ok_or(ashpd::Error::NoResponse)?;
        let points = stream.size().filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| (w as u32, h as u32));
        Ok(Grant { fd, node: stream.pipe_wire_node_id(), points, can_control })
    }
}

async fn open_control() -> Result<Open> {
    let remote = RemoteDesktop::new().await?;
    let session = remote.create_session().await?;
    let chosen = async {
        remote.select_devices(&session, DeviceType::Keyboard | DeviceType::Pointer, None, PersistMode::DoNot).await?.response()
    }.await;
    if let Err(error) = chosen {
        let _ = session.close().await;
        return Err(error);
    }
    Ok(Open::Control(remote, session))
}

/// Ends when `input` has no sender any more.
pub async fn run(control: bool, mut input: UnboundedReceiver<ShareInput>, tell: Tell) {
    let opened = async {
        let cast = Screencast::new().await?;
        let open = Open::new(&cast, control).await?;
        Ok::<_, ashpd::Error>((cast, open))
    }.await;
    let (cast, open) = match opened {
        Ok(both) => both,
        Err(error) => {
            eprintln!("sharing: {error}");
            log::problem(Problem::Portal, portal_code(&error));
            return tell(ShareEvent::Failed);
        }
    };
    // The person may take a while to answer, or the session ends before that.
    let answer = tokio::select! {
        answer = open.start(&cast) => Some(answer),
        () = async { while input.recv().await.is_some() {} } => None,
    };
    let node = match answer {
        Some(Ok(grant)) => {
            let node = grant.node;
            log::note(Event::Screen(if grant.can_control { ScreenWord::Control } else { ScreenWord::View }));
            tell(ShareEvent::Ready(grant));
            Some(node)
        }
        Some(Err(error)) => {
            eprintln!("sharing: {error}");
            log::problem(Problem::Portal, portal_code(&error));
            tell(ShareEvent::Failed);
            None
        }
        None => None,
    };
    if let Some(node) = node {
        let mut keyboard = Held::default();
        let end = open.wait_for_end();
        let mut end = std::pin::pin!(end);
        loop {
            tokio::select! {
                next = input.recv() => match next {
                    Some(input) => if let Open::Control(remote, session) = &open {
                        let to = Target { remote, session, node };
                        if let Err(error) = to.take(input, &mut keyboard).await {
                            eprintln!("input: {error}");
                            log::problem(Problem::Input, portal_code(&error));
                        }
                    },
                    None => break,
                },
                () = &mut end => {
                    log::note(Event::Screen(ScreenWord::Stopped));
                    tell(ShareEvent::Ended);
                    return;
                }
            }
        }
        if let Open::Control(remote, session) = &open {
            let _ = Target { remote, session, node }.take(ShareInput::ReleaseAll, &mut keyboard).await;
        }
    }
    open.close().await;
}

/// What is pressed at the moment.
#[derive(Default)]
struct Held { keys: Vec<Key>, buttons: Vec<i32> }

#[derive(Clone, Copy, PartialEq)]
enum Key { Code(i32), Sign(i32) }

struct Target<'a> { remote: &'a RemoteDesktop<'static>, session: &'a Session<'static, RemoteDesktop<'static>>, node: u32 }

fn state(is_down: bool) -> KeyState {
    if is_down { KeyState::Pressed } else { KeyState::Released }
}

impl Target<'_> {
    async fn take(&self, input: ShareInput, held: &mut Held) -> Result<()> {
        match input {
            ShareInput::ReleaseAll => {
                for key in std::mem::take(&mut held.keys).into_iter().rev() {
                    self.key(key, false).await?;
                }
                for button in std::mem::take(&mut held.buttons) {
                    self.remote.notify_pointer_button(self.session, button, KeyState::Released).await?;
                }
            }
            ShareInput::Do(Action::Move { x, y }) =>
                self.remote.notify_pointer_motion_absolute(self.session, self.node, x.max(0.0).into(), y.max(0.0).into()).await?,
            ShareInput::Do(Action::Button { button, is_down }) => {
                let button = BUTTONS[button.min(2) as usize];
                held.buttons.retain(|b| *b != button);
                if is_down {
                    held.buttons.push(button);
                }
                self.remote.notify_pointer_button(self.session, button, state(is_down)).await?;
            }
            ShareInput::Do(Action::Wheel { pixels: Some((right, up)), .. }) =>
                self.remote.notify_pointer_axis(self.session, right.into(), (-up).into(), false).await?,
            ShareInput::Do(Action::Wheel { right, up, .. }) => {
                if up != 0 {
                    self.remote.notify_pointer_axis_discrete(self.session, Axis::Vertical, -up).await?;
                }
                if right != 0 {
                    self.remote.notify_pointer_axis_discrete(self.session, Axis::Horizontal, right).await?;
                }
            }
            ShareInput::Do(Action::Key(press)) => self.press(&press, held).await?,
            ShareInput::Do(Action::Text(text)) => for c in text.chars().filter(|c| *c != '\r') {
                let key = Key::Sign(keys::keysym(c) as i32);
                self.key(key, true).await?;
                self.key(key, false).await?;
            },
        }
        Ok(())
    }

    async fn key(&self, key: Key, is_down: bool) -> Result<()> {
        match key {
            Key::Code(code) => self.remote.notify_keyboard_keycode(self.session, code, state(is_down)).await,
            Key::Sign(sign) => self.remote.notify_keyboard_keysym(self.session, sign, state(is_down)).await,
        }
    }

    async fn set(&self, key: Key, is_down: bool, held: &mut Held) -> Result<()> {
        held.keys.retain(|k| *k != key);
        if is_down {
            held.keys.push(key);
        }
        self.key(key, is_down).await
    }

    async fn press(&self, press: &Press, held: &mut Held) -> Result<()> {
        let Some(code) = keys::linux_code(press.code) else { return Ok(()) };
        // With a held key the letter counts, not its place on the keyboard.
        let key = match keys::sign(press.code) {
            Some(sign) if press.modifiers != 0 => Key::Sign(keys::keysym(sign) as i32),
            _ => Key::Code(code.into()),
        };
        let with: Vec<Key> = keys::modifier_codes(if keys::is_modifier(code) { 0 } else { press.modifiers }).map(|k| Key::Code(k.into())).collect();
        if !press.is_down {
            self.set(key, false, held).await?;
            for modifier in with.into_iter().rev() {
                self.set(modifier, false, held).await?;
            }
            return Ok(());
        }
        if press.is_repeat {
            self.set(key, false, held).await?;
        }
        for modifier in with {
            if !held.keys.contains(&modifier) {
                self.set(modifier, true, held).await?;
            }
        }
        self.set(key, true, held).await
    }
}
