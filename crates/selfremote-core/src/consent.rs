//! Permission of the person in front of the computer. A help program answers
//! nobody before that person has allowed the session, and it lets them take
//! mouse, keyboard, files and terminal back at any time.
//!
//! One gate serves exactly one session. Afterwards it stays shut, so the
//! number that led here is worthless. When the line breaks, the session waits
//! a short time for the very same device. A goodbye from either side is final.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use tokio::sync::{oneshot, watch};

use crate::protocol::pb::{self, control_envelope::Payload};
use crate::pty_service::PtyManager;

/// Sent instead of a final answer while the person is being asked.
pub const AWAITING_CONSENT: &str = "awaiting-consent";
/// The person said no, or this number has already been used.
pub const CONSENT_DENIED: &str = "consent-denied";
pub const CONSENT_TIMEOUT: &str = "consent-timeout";
/// Another request is on the screen right now.
pub const CONSENT_BUSY: &str = "consent-busy";
/// Status text for the waiting admin.
pub const STATUS_AWAITING_CONSENT: &str = "awaiting consent";

pub const CONSENT_WAIT: Duration = Duration::from_secs(90);

/// A broken line may come back for this long without another question.
pub const RESUME_WAIT: Duration = Duration::from_secs(120);

/// Files count as open for this long after the last access.
const FILES_SHOWN_FOR: Duration = Duration::from_secs(30);
const FULL_DESKTOP: &str = "__openuu_full_desktop__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    View,
    Control,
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
}

pub struct ConsentGate {
    state: Mutex<State>,
    control: watch::Sender<bool>,
    next_id: AtomicU32,
    wait_ms: AtomicU64,
    resume_ms: AtomicU64,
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
            }),
            control: watch::channel(false).0,
            next_id: AtomicU32::new(0),
            wait_ms: AtomicU64::new(CONSENT_WAIT.as_millis() as u64),
            resume_ms: AtomicU64::new(RESUME_WAIT.as_millis() as u64),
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
        state
    }

    fn close(&self, state: &mut State) {
        state.phase = Phase::Over;
        state.lost_since = None;
        self.control.send_replace(false);
        Self::stop_tools(state);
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

    /// Gives or takes back mouse, keyboard, files and terminal.
    pub fn set_control(&self, allowed: bool) -> bool {
        let mut state = self.lock();
        if state.phase != Phase::Running {
            return false;
        }
        self.control.send_replace(allowed);
        if !allowed {
            Self::stop_tools(&mut state);
        }
        true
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
            interrupted: state.lost_since.is_some(),
        }
    }

    pub(crate) fn note_file_use(&self) {
        self.lock().last_file_use = Some(Instant::now());
    }

    pub(crate) fn watch_terminals(&self, terminals: &Arc<PtyManager>) {
        self.lock().terminals.push(Arc::downgrade(terminals));
    }

    /// Registers a running transfer. None when control has been taken back.
    pub(crate) fn begin_transfer(self: &Arc<Self>, id: &str) -> Option<Transfer> {
        let mut state = self.lock();
        if !self.has_control() {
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
        if self.has_control() {
            return Some(payload);
        }
        match payload {
            // An app id may also start a program. Watching means the desktop.
            Payload::StartSession(ref start) if start.bundle_id != FULL_DESKTOP => None,
            Payload::AudioControl(audio) => Some(Payload::AudioControl(pb::AudioControlRequest {
                mute_host: false,
                ..audio
            })),
            // Answered with a refusal by the tool policy.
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
