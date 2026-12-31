//! Takes the screen, encodes it and hands it to the core, in a thread of its own.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::bridge::Bridge;
use crate::encoder::Encoder;
use crate::log::{self, Event, Pictures, Problem};
use crate::quality::{Congestion, Line, Picture};

/// The id under which every client knows the whole screen.
pub const DESKTOP: u32 = 0x7FFF_FF00;
/// A picture that did not change is sent again, sharper, and later as a sign of life.
const REFINE_AFTER: Duration = Duration::from_millis(120);
const REFINE_PASSES: u32 = 3;
const SIGN_OF_LIFE: Duration = Duration::from_millis(450);
/// Nothing has happened for a while: look less often.
const CALM_AFTER: Duration = Duration::from_secs(3);
const CALM_PAUSE: Duration = Duration::from_millis(40);
const RAISE_PAUSE: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(100);
const NO_SCREEN_PAUSE: Duration = Duration::from_millis(5);
const PAUSED_NAP: Duration = Duration::from_millis(30);
/// How often the log says how it goes, and how long a screen may stay without a picture.
const REPORT: Duration = Duration::from_secs(5);
const CANNOT_OPEN: i32 = 1;
const GAVE_UP: i32 = 2;

/// Where pictures come from. BGRx, the top row first.
pub trait Screen {
    /// Looks at the screen. True when it differs from the last picture; false also while there is none.
    fn look(&mut self) -> bool;
    fn size(&self) -> Option<(u32, u32)>;
    fn pixels(&self) -> (&[u8], usize);
    /// What the client counts in: the mouse is reported in these points.
    fn points(&self) -> (u32, u32);
    /// The other side is new or back and has to hear again what does not change often.
    fn greet(&mut self) {}
}

pub type OpenScreen = Box<dyn FnOnce() -> Option<Box<dyn Screen>> + Send>;

#[derive(Default)]
pub struct Shared {
    line: Mutex<Line>,
    congestion: Mutex<Congestion>,
    want_key: AtomicBool,
    is_paused: AtomicBool,
    is_over: AtomicBool,
}

impl Shared {
    /// The line broke. The same person may come back without a new permission.
    pub fn set_paused(&self, is_paused: bool) {
        self.is_paused.store(is_paused, Ordering::Release);
    }

    pub fn change(&self, change: impl FnOnce(&mut Line)) {
        change(&mut lock(&self.line));
    }

    pub fn request_key(&self) {
        self.want_key.store(true, Ordering::Release);
    }

    pub fn congested(&self) {
        lock(&self.congestion).hint(Instant::now());
    }

    pub fn reset(&self) {
        *lock(&self.line) = Line::default();
        *lock(&self.congestion) = Congestion::default();
    }

    fn line(&self) -> Line {
        Line { congestion: lock(&self.congestion).level(Instant::now()), ..*lock(&self.line) }
    }
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct Stream { shared: Arc<Shared>, thread: Option<JoinHandle<()>> }

impl Stream {
    /// `on_broken` is called when the screen cannot be read at all.
    pub fn start(bridge: Arc<Bridge>, shared: Arc<Shared>, open: OpenScreen, on_broken: impl FnOnce() + Send + 'static) -> Self {
        shared.is_over.store(false, Ordering::Release);
        shared.set_paused(false);
        shared.request_key();
        let inner = shared.clone();
        let thread = std::thread::Builder::new().name("picture".into()).spawn(move || match open() {
            Some(screen) => Sender { bridge, shared: inner, screen, encoder: None, raised: Instant::now(), is_hardware: true, report: Report::new() }.run(),
            None => on_broken(),
        });
        Self { shared, thread: thread.ok() }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Sender {
    bridge: Arc<Bridge>,
    shared: Arc<Shared>,
    screen: Box<dyn Screen>,
    encoder: Option<Encoder>,
    raised: Instant,
    is_hardware: bool,
    report: Report,
}

/// What was sent since the last line in the log.
struct Report { since: Instant, pictures: u32, bytes: u64 }

impl Report {
    fn new() -> Self {
        Self { since: Instant::now(), pictures: 0, bytes: 0 }
    }

    fn write(&mut self, picture: Option<Picture>, rtt: u32) {
        let time = self.since.elapsed();
        if time < REPORT {
            return;
        }
        match picture.filter(|_| self.pictures > 0) {
            Some(p) => log::note(Event::Picture(Pictures {
                fps: (self.pictures as f32 / time.as_secs_f32()).round() as u32, size: (p.width, p.height), kbps: p.bitrate / 1000,
                sent: (self.bytes * 8 / time.as_millis().max(1) as u64) as u32, rtt,
            })),
            None => log::problem(Problem::NoPicture, 0),
        }
        *self = Self::new();
    }
}

impl Sender {
    fn run(mut self) {
        let begin = Instant::now();
        let (mut next, mut changed, mut sent, mut passes) = (begin, begin, begin, 0);
        let mut was_paused = true;
        while !self.shared.is_over.load(Ordering::Acquire) {
            if self.shared.is_paused.load(Ordering::Acquire) {
                was_paused = true;
                std::thread::sleep(PAUSED_NAP);
                continue;
            }
            if std::mem::take(&mut was_paused) {
                self.screen.greet();
                self.shared.request_key();
                self.report = Report::new();
            }
            self.report.write(self.encoder.as_ref().map(|e| e.picture), self.shared.line().rtt);
            let is_new = self.screen.look();
            let Some(source) = self.screen.size() else {
                std::thread::sleep(NO_SCREEN_PAUSE);
                continue;
            };
            let now = Instant::now();
            if is_new {
                (changed, passes) = (now, 0);
            }
            let wanted = self.shared.line().picture(source.0, source.1);
            let is_refining = !is_new && passes < REFINE_PASSES && now - changed >= REFINE_AFTER * (passes + 1);
            let is_due = is_new || is_refining || now - sent >= SIGN_OF_LIFE || self.shared.want_key.load(Ordering::Acquire);
            if is_due {
                if !self.prepare(source, wanted) {
                    std::thread::sleep(RETRY);
                    continue;
                }
                passes += u32::from(is_refining);
                self.send(begin.elapsed());
                sent = now;
            }
            next = pace(next, wanted.fps, now - changed > CALM_AFTER);
        }
    }

    /// Brings the encoder to the wanted size and data rate, without a restart where that is possible.
    fn prepare(&mut self, source: (u32, u32), wanted: Picture) -> bool {
        if let Some(encoder) = self.encoder.as_mut().filter(|e| e.fits(source, &wanted)) {
            let now = encoder.picture.bitrate;
            // Small steps are not worth it, and a rise that costs a restart has to wait.
            let is_same = now.abs_diff(wanted.bitrate) * 20 <= now;
            if is_same || encoder.set_bitrate(wanted.bitrate) || (wanted.bitrate > now && self.raised.elapsed() < RAISE_PAUSE) {
                return true;
            }
        }
        self.raised = Instant::now();
        self.encoder = None; // Some graphics cards allow only one at a time.
        self.encoder = Encoder::open(source, wanted, self.is_hardware);
        if let Some(encoder) = &self.encoder {
            log::note(Event::Encoder(encoder.name()));
            eprintln!("picture: {} {}x{} {} fps {} kbit/s", encoder.name(), wanted.width, wanted.height, wanted.fps, wanted.bitrate / 1000);
        }
        if self.encoder.is_none() {
            log::problem(Problem::Encoder, CANNOT_OPEN);
        }
        self.encoder.is_some()
    }

    fn send(&mut self, time: Duration) {
        let Some(encoder) = self.encoder.as_mut() else { return };
        let want_key = self.shared.want_key.swap(false, Ordering::AcqRel);
        let points = self.screen.points();
        // Clients halve this number, it dates from screens with double resolution.
        let double = |side: u32| (side * 2).clamp(2, 65_534) as u16;
        let (pixels, stride) = self.screen.pixels();
        match encoder.encode(pixels, stride, want_key) {
            Ok(Some(packet)) => {
                self.report.pictures += 1;
                self.report.bytes += packet.data.len() as u64;
                let result = self.bridge.send_picture(DESKTOP, packet.is_key, time.as_micros() as u64, (double(points.0), double(points.1)), packet.data);
                if result < 0 && packet.is_key {
                    self.shared.request_key();
                }
            }
            Ok(None) => if want_key { self.shared.request_key() },
            Err(_) => {
                // The video unit has given up. The processor always works.
                log::problem(Problem::Encoder, GAVE_UP);
                self.is_hardware = false;
                self.encoder = None;
                self.shared.request_key();
            }
        }
    }
}

/// Waits for the next picture and returns when it is due.
fn pace(due: Instant, fps: u32, is_calm: bool) -> Instant {
    let step = Duration::from_secs(1) / fps.max(1);
    let next = due + if is_calm { step.max(CALM_PAUSE) } else { step };
    let now = Instant::now();
    if next <= now {
        return now;
    }
    std::thread::sleep(next - now);
    next
}
