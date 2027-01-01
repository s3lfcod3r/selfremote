//! Permission of the person in front of the computer. A help program answers
//! nobody before that person has allowed the session, and it lets them take
//! mouse, keyboard, files and terminal back at any time. Files and terminal are
//! never part of that first answer: each has its own question on first use.
//!
//! One gate serves exactly one session. Afterwards it stays shut, so the
//! number that led here is worthless. When the line breaks, the session waits
//! a short time for the very same device. A goodbye from either side is final.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use tokio::sync::{oneshot, watch};

use crate::assist::What;
use crate::protocol::pb::{self, assist::Kind, control_envelope::Payload};
use crate::pty_service::PtyManager;

/// Sent instead of a final answer while the person is being asked.
pub const AWAITING_CONSENT: &str = "awaiting-consent";
/// The person said no, or this number has already been used.
pub const CONSENT_DENIED: &str = "consent-denied";
pub const CONSENT_TIMEOUT: &str = "consent-timeout";
/// Another request is on the screen right now.
pub const CONSENT_BUSY: &str = "consent-busy";
/// This computer does not offer it.
pub const NOT_OFFERED: &str = "not-offered";
/// Status text for the waiting admin.
pub const STATUS_AWAITING_CONSENT: &str = "awaiting consent";

pub const CONSENT_WAIT: Duration = Duration::from_secs(90);

/// A broken line may come back for this long without another question.
pub const RESUME_WAIT: Duration = Duration::from_secs(120);

/// A question about files or terminal goes away unanswered after this time.
/// Long enough to pick a folder on a phone.
pub const TOOL_WAIT: Duration = Duration::from_secs(120);

/// After a no the other side cannot ask again for this long.
pub const TOOL_PAUSE: Duration = Duration::from_secs(15);

/// Files count as open for this long after the last access.
const FILES_SHOWN_FOR: Duration = Duration::from_secs(30);
const FULL_DESKTOP: &str = "__openuu_full_desktop__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    View,
    Control,
}

/// What control alone does not include.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Files = 1,
    Terminal = 2,
    /// Facts about the computer.
    Info = 3,
    /// Every restart has its own question, a yes is used up at once.
    Restart = 4,
    /// Administrator rights. Windows asks the person once more.
    Elevate = 5,
}

impl Tool {
    pub fn from_number(number: u8) -> Option<Self> {
        [Self::Files, Self::Terminal, Self::Info, Self::Restart, Self::Elevate]
            .into_iter()
            .find(|tool| *tool as u8 == number)
    }

    pub(crate) fn of(what: What) -> Option<Self> {
        match what {
            What::Host => None,
            What::Info => Some(Self::Info),
            What::Restart => Some(Self::Restart),
            What::Elevate => Some(Self::Elevate),
        }
    }
}

#[derive(Default)]
struct ToolState {
    allowed: bool,
    refused_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready = 0,
    Asking = 1,
    Running = 2,
    Over = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub request_id: u32,
    pub control: bool,
    pub files_open: bool,
    pub terminal_open: bool,
    pub files_allowed: bool,
    pub terminal_allowed: bool,
    pub info_allowed: bool,
    pub elevate_allowed: bool,
    /// The person is being asked about this right now.
    pub question: Option<Tool>,
    /// The line is broken and the session waits for the same device.
    pub interrupted: bool,
}

struct State {
    phase: Phase,
    /// Proven key of the device the person was asked about.
    owner: Option<String>,
    /// Which grant is the current one. An older one must not end the session.
    grant: u32,
    lost_since: Option<Instant>,
    reply: Option<oneshot::Sender<Option<Permission>>>,
    last_file_use: Option<Instant>,
    transfers: Vec<String>,
    terminals: Vec<Weak<PtyManager>>,
    files: ToolState,
    terminal: ToolState,
    info: ToolState,
    restart: ToolState,
    elevate: ToolState,
    question: Option<(Tool, Instant)>,
}

impl State {
    fn tool(&mut self, tool: Tool) -> &mut ToolState {
        match tool {
            Tool::Files => &mut self.files,
            Tool::Terminal => &mut self.terminal,
            Tool::Info => &mut self.info,
            Tool::Restart => &mut self.restart,
            Tool::Elevate => &mut self.elevate,
        }
    }

    fn refuse(&mut self, tool: Tool) {
        *self.tool(tool) = ToolState { allowed: false, refused_at: Some(Instant::now()) };
        if self.question.is_some_and(|(asked, _)| asked == tool) {
            self.question = None;
        }
        match tool {
            Tool::Files => {
                for id in self.transfers.drain(..) {
                    crate::transport::cancel_file_transfer(&id);
                }
                self.last_file_use = None;
            }
            Tool::Terminal => {
                for terminals in self.terminals.iter().filter_map(Weak::upgrade) {
                    terminals.close_all();
                }
            }
            // The app itself ends what it started.
            Tool::Info | Tool::Restart | Tool::Elevate => {}
        }
    }
}

pub struct ConsentGate {
    state: Mutex<State>,
    control: watch::Sender<bool>,
    next_id: AtomicU32,
    wait_ms: AtomicU64,
    resume_ms: AtomicU64,
    app_files: AtomicBool,
    /// One bit per tool of the app, see `offer`.
    offers: AtomicU8,
}

impl std::fmt::Debug for ConsentGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ConsentGate({:?})", self.status())
    }
}

/// An open request. Dropping it early takes the question off the screen, and an
/// answer given in that very instant must not leave a permission behind.
struct Asking<'a> {
    gate: &'a ConsentGate,
    granted: bool,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        if self.granted {
            return;
        }
        let mut state = self.gate.lock();
        state.reply = None;
        match state.phase {
            Phase::Asking => state.phase = Phase::Ready,
            Phase::Running => {
                drop(state);
                self.gate.finish();
            }
            Phase::Ready | Phase::Over => {}
        }
    }
}

/// An allowed session. Dropping it ends the permission for good, unless the
/// same device has come back over a new line in the meantime.
pub struct Grant {
    gate: Arc<ConsentGate>,
    number: u32,
    pub permission: Permission,
}

impl Grant {
    pub fn gate(&self) -> &Arc<ConsentGate> {
        &self.gate
    }

    /// The line broke without a goodbye: keep the permission for a short time.
    pub(crate) fn interrupt(self) {
        let mut state = self.gate.lock();
        if state.phase == Phase::Running && state.grant == self.number {
            state.grant += 1; // dropping this one does nothing any more
            state.lost_since = Some(Instant::now());
            ConsentGate::stop_tools(&mut state);
        }
    }
}

impl Drop for Grant {
    fn drop(&mut self) {
        let mut state = self.gate.lock();
        if state.grant == self.number {
            self.gate.close(&mut state);
        }
    }
}

impl ConsentGate {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                phase: Phase::Ready,
                owner: None,
                grant: 0,
                lost_since: None,
                reply: None,
                last_file_use: None,
                transfers: Vec::new(),
                terminals: Vec::new(),
                files: ToolState::default(),
                terminal: ToolState::default(),
                info: ToolState::default(),
                restart: ToolState::default(),
                elevate: ToolState::default(),
                question: None,
            }),
            control: watch::channel(false).0,
            next_id: AtomicU32::new(0),
            wait_ms: AtomicU64::new(CONSENT_WAIT.as_millis() as u64),
            resume_ms: AtomicU64::new(RESUME_WAIT.as_millis() as u64),
            app_files: AtomicBool::new(false),
            offers: AtomicU8::new(0),
        })
    }

    #[cfg(test)]
    pub fn set_wait(&self, wait: Duration) {
        self.wait_ms.store(wait.as_millis() as u64, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn set_resume_wait(&self, wait: Duration) {
        self.resume_ms.store(wait.as_millis() as u64, Ordering::Relaxed);
    }

    /// Every look at the state also ends a session that waited too long.
    fn lock(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let wait = Duration::from_millis(self.resume_ms.load(Ordering::Relaxed));
        if state.lost_since.is_some_and(|since| since.elapsed() >= wait) {
            self.close(&mut state);
        }
        if let Some((tool, since)) = state.question {
            if since.elapsed() >= TOOL_WAIT {
                state.refuse(tool);
            }
        }
        state
    }

    fn close(&self, state: &mut State) {
        state.phase = Phase::Over;
        state.lost_since = None;
        self.control.send_replace(false);
        Self::take_tools(state);
    }

    fn current_id(&self) -> u32 {
        self.next_id.load(Ordering::Relaxed)
    }

    /// Is a question possible right now? Otherwise the reason for the refusal.
    pub fn check_free(&self) -> Result<(), &'static str> {
        match self.lock().phase {
            Phase::Ready => Ok(()),
            Phase::Asking => Err(CONSENT_BUSY),
            Phase::Running | Phase::Over => Err(CONSENT_DENIED),
        }
    }

    /// The permission of a session whose line broke, only for the device the
    /// person agreed to. It may come back before this side noticed the loss.
    pub(crate) fn resume(self: &Arc<Self>, peer: &str) -> Option<Grant> {
        let mut state = self.lock();
        if state.phase != Phase::Running || state.owner.as_deref() != Some(peer) {
            return None;
        }
        Self::stop_tools(&mut state);
        state.lost_since = None;
        state.grant += 1;
        let permission = if self.has_control() { Permission::Control } else { Permission::View };
        Some(Grant { gate: Arc::clone(self), number: state.grant, permission })
    }

    /// Puts the question about the device `peer` on the screen and waits.
    /// `gone` resolves when the other side gives up.
    pub async fn ask(
        self: &Arc<Self>,
        peer: &str,
        gone: impl std::future::Future<Output = ()>,
    ) -> Result<Grant, &'static str> {
        let (tx, rx) = oneshot::channel();
        let (mut asking, number) = {
            let mut state = self.lock();
            match state.phase {
                Phase::Ready => {}
                Phase::Asking => return Err(CONSENT_BUSY),
                Phase::Running | Phase::Over => return Err(CONSENT_DENIED),
            }
            state.phase = Phase::Asking;
            state.owner = Some(peer.to_string());
            state.reply = Some(tx);
            self.next_id.fetch_add(1, Ordering::Relaxed);
            state.grant += 1;
            (Asking { gate: self, granted: false }, state.grant)
        };
        let wait = Duration::from_millis(self.wait_ms.load(Ordering::Relaxed));
        let answer = tokio::select! {
            answer = rx => answer.ok().flatten().ok_or(CONSENT_DENIED),
            _ = gone => Err(CONSENT_DENIED),
            _ = tokio::time::sleep(wait) => Err(CONSENT_TIMEOUT),
        };
        let permission = answer?;
        asking.granted = true;
        Ok(Grant { gate: Arc::clone(self), number, permission })
    }

    /// Answer of the person. An outdated request id changes nothing.
    pub fn answer(&self, request_id: u32, permission: Option<Permission>) -> bool {
        let mut state = self.lock();
        if state.phase != Phase::Asking || self.current_id() != request_id {
            return false;
        }
        let Some(reply) = state.reply.take() else {
            return false;
        };
        state.phase = if permission.is_some() { Phase::Running } else { Phase::Over };
        self.control.send_replace(permission == Some(Permission::Control));
        let _ = reply.send(permission);
        true
    }

    /// Gives mouse and keyboard, or takes them back together with files and terminal.
    pub fn set_control(&self, allowed: bool) -> bool {
        let mut state = self.lock();
        if state.phase != Phase::Running {
            return false;
        }
        self.control.send_replace(allowed);
        if !allowed {
            Self::take_tools(&mut state);
        }
        true
    }

    /// The other side wants to use `tool`. Without a permission this puts the
    /// question on the screen and says why it does not work yet.
    pub(crate) fn use_tool(&self, tool: Tool) -> Result<(), &'static str> {
        if !matches!(tool, Tool::Files | Tool::Terminal) && self.offers.load(Ordering::Relaxed) & 1 << tool as u8 == 0 {
            return Err(NOT_OFFERED);
        }
        let mut state = self.lock();
        if state.phase != Phase::Running || !(self.has_control() || tool == Tool::Info) {
            return Err(CONSENT_DENIED);
        }
        if state.tool(tool).allowed {
            if tool == Tool::Files {
                state.last_file_use = Some(Instant::now());
            }
            return Ok(());
        }
        if state.tool(tool).refused_at.is_some_and(|at| at.elapsed() < TOOL_PAUSE) {
            return Err(CONSENT_DENIED);
        }
        match state.question {
            Some((asked, _)) if asked == tool => Err(AWAITING_CONSENT),
            Some(_) => Err(CONSENT_BUSY),
            None => {
                state.question = Some((tool, Instant::now()));
                Err(AWAITING_CONSENT)
            }
        }
    }

    /// Answer of the person, or later their wish to end the permission. A yes
    /// only counts while the question is open: then no click from afar arrives.
    pub fn set_tool(&self, tool: Tool, allowed: bool) -> bool {
        let mut state = self.lock();
        if state.phase != Phase::Running {
            return false;
        }
        if !allowed {
            state.refuse(tool);
            // Closes a terminal that opened in this very moment.
            self.control.send_replace(self.has_control());
            return true;
        }
        if state.question.is_none_or(|(asked, _)| asked != tool) {
            return false;
        }
        state.question = None;
        *state.tool(tool) = ToolState { allowed: tool != Tool::Restart, refused_at: None };
        true
    }

    /// Questions the app can handle. Anything else is refused without asking.
    pub(crate) fn offer(&self, tools: &[Tool]) {
        self.offers.store(tools.iter().fold(0, |bits, tool| bits | 1 << *tool as u8), Ordering::Relaxed);
    }

    pub(crate) fn allows(&self, tool: Tool) -> bool {
        self.lock().tool(tool).allowed && self.has_control()
    }

    /// The app shows a folder the person picked, the core must not read anything itself.
    pub fn leave_files_to_app(&self) {
        self.app_files.store(true, Ordering::Relaxed);
    }

    pub(crate) fn app_has_files(&self) -> bool {
        self.app_files.load(Ordering::Relaxed)
    }

    fn finish(&self) {
        self.close(&mut self.lock());
    }

    fn stop_tools(state: &mut State) {
        for id in state.transfers.drain(..) {
            crate::transport::cancel_file_transfer(&id);
        }
        for terminals in state.terminals.iter().filter_map(Weak::upgrade) {
            terminals.close_all();
        }
        state.last_file_use = None;
        state.question = None;
    }

    fn take_tools(state: &mut State) {
        Self::stop_tools(state);
        state.files = ToolState::default();
        state.terminal = ToolState::default();
        state.info = ToolState::default();
        state.restart = ToolState::default();
        state.elevate = ToolState::default();
    }

    pub fn has_control(&self) -> bool {
        *self.control.borrow()
    }

    pub(crate) fn watch_control(&self) -> watch::Receiver<bool> {
        self.control.subscribe()
    }

    pub fn status(&self) -> Status {
        let state = self.lock();
        Status {
            phase: state.phase,
            request_id: self.current_id(),
            control: self.has_control(),
            files_open: !state.transfers.is_empty()
                || state.last_file_use.is_some_and(|t| t.elapsed() < FILES_SHOWN_FOR),
            terminal_open: state
                .terminals
                .iter()
                .filter_map(Weak::upgrade)
                .any(|t| t.open_count() > 0),
            files_allowed: state.files.allowed,
            terminal_allowed: state.terminal.allowed,
            info_allowed: state.info.allowed,
            elevate_allowed: state.elevate.allowed,
            question: state.question.map(|(tool, _)| tool),
            interrupted: state.lost_since.is_some(),
        }
    }

    pub(crate) fn watch_terminals(&self, terminals: &Arc<PtyManager>) {
        self.lock().terminals.push(Arc::downgrade(terminals));
    }

    /// Registers a running transfer. Without a permission it asks for one and returns None.
    pub(crate) fn begin_transfer(self: &Arc<Self>, id: &str) -> Option<Transfer> {
        self.use_tool(Tool::Files).ok()?;
        let mut state = self.lock();
        if !state.files.allowed {
            return None;
        }
        state.last_file_use = Some(Instant::now());
        state.transfers.push(id.to_string());
        Some(Transfer { gate: Arc::clone(self), id: id.to_string() })
    }

    /// Decides about a message from the admin. The list names what is allowed,
    /// so a message type added later stays out until somebody thinks about it.
    pub(crate) fn filter_inbound(&self, payload: Payload) -> Option<Payload> {
        // Never let the other side turn the person's own screen black.
        if matches!(payload, Payload::HostScreenPowerReq(_)) {
            return None;
        }
        // While a question is open nobody but the person may reach the buttons.
        let is_asked = self.lock().question.is_some();
        if let Payload::Assist(assist) = &payload {
            return match assist.kind {
                Some(Kind::Text(_) | Kind::Ask(_) | Kind::Screen(_)) => Some(payload),
                // A drawing must not cover the question.
                Some(Kind::Stroke(_)) if !is_asked => Some(payload),
                _ => None,
            };
        }
        if self.has_control() && !is_asked {
            return Some(payload);
        }
        match payload {
            Payload::TermData(_) | Payload::TermResize(_) | Payload::TermCredit(_) | Payload::TermClose(_)
                if self.has_control() => Some(payload),
            // An app id may also start a program. Watching means the desktop.
            Payload::StartSession(ref start) if start.bundle_id != FULL_DESKTOP => None,
            Payload::AudioControl(audio) => Some(Payload::AudioControl(pb::AudioControlRequest {
                mute_host: false,
                ..audio
            })),
            // Answered with a refusal when it is not allowed.
            Payload::FsReq(_) | Payload::TermOpen(_) => Some(payload),
            Payload::StartSession(_)
            | Payload::StopSession(_)
            | Payload::ListAppsReq(_)
            | Payload::RequestKeyframe(_)
            | Payload::StreamQuality(_)
            | Payload::Ping(_)
            | Payload::Pong(_)
            | Payload::Voice(_) => Some(payload),
            _ => None,
        }
    }

    /// Clipboard and notifications may hold private text that is not on screen.
    pub(crate) fn allows_outbound(&self, payload: &Payload) -> bool {
        self.has_control()
            || !matches!(
                payload,
                Payload::ClipboardSync(_) | Payload::Notification(_) | Payload::BadgeUpdate(_)
            )
    }
}

pub(crate) struct Transfer {
    gate: Arc<ConsentGate>,
    id: String,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        let mut state = self.gate.lock();
        if let Some(at) = state.transfers.iter().position(|t| *t == self.id) {
            state.transfers.remove(at);
            state.last_file_use = Some(Instant::now());
        }
    }
}

#[cfg(test)]
#[path = "consent_tests.rs"]
mod tests;
