//! What happened, for a file the person can send to the helper. Kept in memory only, see save.rs.
//! An allowlist: only the words below and small numbers get in. Never pass on a text of the system or of a library.
use std::collections::VecDeque;
use std::fmt::{self, Display, Formatter};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::bridge::{Network, Phase, Status, Tool};
use crate::quality::Tier;
use crate::system::{self, Moment};

const MOST_LINES: usize = 2000;
/// The same problem again and again is one line a minute.
const PROBLEM_PAUSE: Duration = Duration::from_secs(60);
/// The number of a session has nine digits. Nothing that long gets through.
const MOST_CODE: i32 = 999_999;
const MOST_COUNT: u32 = 999_999;

/// A thread the session needs has crashed. The window ends the session and offers the file.
pub static HAS_CRASHED: AtomicBool = AtomicBool::new(false);
const NEEDED: [&str; 3] = ["session", "picture", "desktop"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer { Control, View, No }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By { Person, Browser, Timeout, Crash }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenWord { Asking, Control, View, Stopped }

/// The codes: portal see `portal_code`, encoder 1 = cannot open, 2 = gave up,
/// sound 1 = nothing to record, 2 = encoder, 3 = loudspeaker, save as portal or an error number of Linux; otherwise 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem { Core, NoServer, NoScreen, NoPicture, Portal, Encoder, Sound, Microphone, Clipboard, Input, Message, Save }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pictures { pub fps: u32, pub size: (u32, u32), pub kbps: u32, pub sent: u32, pub rtt: u32 }

#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    Start,
    Server(Network),
    Asked,
    Answered(Answer),
    Way(Tier),
    Screen(ScreenWord),
    Encoder(&'a str),
    Picture(Pictures),
    Control(bool),
    Question(Tool),
    Allowed(Tool, bool),
    Microphone(bool),
    Interrupted,
    Back,
    Problem(Problem, i32),
    Crash { file: &'a str, line: u32, thread: &'a str },
    Ended(By),
}

/// The word itself if it is known. Everything else stays out.
pub fn known(word: &str, words: &[&'static str]) -> &'static str {
    words.iter().find(|w| **w == word).copied().unwrap_or("other")
}

const ENCODERS: [&str; 3] = ["openh264", "vaapi", "nvenc"];
const THREADS: [&str; 8] = ["main", "session", "picture", "desktop", "sound", "clipboard", "drawing", "facts"];
const PARTS: [&str; 40] = [
    "block", "bridge", "cast", "clipboard", "desk", "encoder", "input", "keys", "libs", "log", "main", "pointer", "quality", "save", "session",
    "share", "single", "sound", "stream", "system", "voice", "workfolder", "ui/mod", "ui/view", "ui/place", "ui/style", "ui/icons", "x11/mod", "x11/input",
    "x11/keymap", "x11/memory", "x11/pointer", "x11/screen", "texts", "chat", "facts", "session/assist", "ui/chat", "x11/ink", "x11/overlay",
];

/// The part of the program a crash happened in.
fn part(file: &str) -> &'static str {
    if file.contains("/selfremote-core/src/") {
        return "core";
    }
    known(file.strip_prefix("src/").and_then(|f| f.strip_suffix(".rs")).unwrap_or(""), &PARTS)
}

fn tool(tool: Tool) -> &'static str {
    match tool { Tool::Files => "files", Tool::Terminal => "terminal", Tool::Info => "info" }
}

impl Display for Event<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let on = |is_on| if is_on { "on" } else { "off" };
        match *self {
            Self::Start => f.write_str("start"),
            Self::Server(n) => write!(f, "server {}", match n {
                Network::Connecting => "connecting", Network::Reachable => "reachable", Network::Offline => "offline", Network::Refused => "refused",
            }),
            Self::Asked => f.write_str("asked"),
            Self::Answered(a) => write!(f, "answered {}", match a { Answer::Control => "control", Answer::View => "view", Answer::No => "no" }),
            Self::Way(w) => write!(f, "way {}", match w { Tier::Lan => "lan", Tier::Direct => "direct", Tier::Relay => "relay" }),
            Self::Screen(s) => write!(f, "screen {}", match s {
                ScreenWord::Asking => "asking", ScreenWord::Control => "control", ScreenWord::View => "view", ScreenWord::Stopped => "stopped",
            }),
            Self::Encoder(name) => write!(f, "encoder {}", known(name, &ENCODERS)),
            Self::Picture(p) => {
                let n = |v: u32| v.min(MOST_COUNT);
                write!(f, "picture fps={} size={}x{} kbps={} sent={} rtt={}", n(p.fps), n(p.size.0), n(p.size.1), n(p.kbps), n(p.sent), n(p.rtt))
            }
            Self::Control(is_on) => write!(f, "control {}", on(is_on)),
            Self::Question(t) => write!(f, "question {}", tool(t)),
            Self::Allowed(t, is_on) => write!(f, "{} {}", tool(t), on(is_on)),
            Self::Microphone(is_on) => write!(f, "microphone {}", on(is_on)),
            Self::Interrupted => f.write_str("interrupted"),
            Self::Back => f.write_str("back"),
            Self::Problem(kind, code) => {
                let kind = match kind {
                    Problem::Core => "core", Problem::NoServer => "no-server", Problem::NoScreen => "no-screen", Problem::NoPicture => "no-picture",
                    Problem::Portal => "portal", Problem::Encoder => "encoder", Problem::Sound => "sound", Problem::Microphone => "microphone",
                    Problem::Clipboard => "clipboard", Problem::Input => "input", Problem::Message => "message", Problem::Save => "save",
                };
                write!(f, "problem {kind} code={}", code.clamp(-MOST_CODE, MOST_CODE))
            }
            Self::Crash { file, line, thread } => write!(f, "problem crash in={} line={} thread={}", part(file), line.min(MOST_COUNT), known(thread, &THREADS)),
            Self::Ended(by) => write!(f, "ended by={}", match by { By::Person => "person", By::Browser => "browser", By::Timeout => "timeout", By::Crash => "crash" }),
        }
    }
}

struct Log { lines: VecDeque<String>, problems: Vec<(Problem, i32, Instant)> }

static LOG: Mutex<Log> = Mutex::new(Log { lines: VecDeque::new(), problems: Vec::new() });

fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Log {
    fn add(&mut self, line: String) {
        if self.lines.len() >= MOST_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    fn is_repeated(&mut self, kind: Problem, code: i32) -> bool {
        self.problems.retain(|p| p.2.elapsed() < PROBLEM_PAUSE);
        let is_repeated = self.problems.iter().any(|p| (p.0, p.1) == (kind, code));
        if !is_repeated {
            self.problems.push((kind, code, Instant::now()));
        }
        is_repeated
    }
}

pub fn note(event: Event) {
    let line = format!("{} {event}", Moment::now().stamp());
    let mut log = log();
    if !matches!(event, Event::Problem(kind, code) if log.is_repeated(kind, code)) {
        log.add(line);
    }
}

pub fn problem(kind: Problem, code: i32) {
    note(Event::Problem(kind, code));
}

/// What the difference between two reports of the core means.
pub fn compare(before: &Status, after: &Status) {
    if before.network != after.network {
        note(Event::Server(after.network));
    }
    if before.phase != after.phase && after.phase == Phase::Asking {
        note(Event::Asked);
    }
    if after.phase != Phase::Running {
        return;
    }
    if before.control != after.control {
        note(Event::Control(after.control));
    }
    if before.interrupted != after.interrupted {
        note(if after.interrupted { Event::Interrupted } else { Event::Back });
    }
    if let Some(tool) = after.question.filter(|_| before.question != after.question) {
        note(Event::Question(tool));
    }
    let tools = [
        (Tool::Files, before.files_allowed, after.files_allowed), (Tool::Terminal, before.terminal_allowed, after.terminal_allowed),
        (Tool::Info, before.info_allowed, after.info_allowed),
    ];
    for (tool, was, is) in tools {
        if was != is {
            note(Event::Allowed(tool, is));
        }
    }
}

/// The name of this program in the log and in the name of its file.
pub const PROGRAM: &str = "help-linux";

/// The reason in place of the message, which could hold names and paths.
pub fn portal_code(error: &ashpd::Error) -> i32 {
    use ashpd::desktop::ResponseError;
    use ashpd::Error;
    match error {
        Error::Response(ResponseError::Cancelled) => 1,
        Error::Response(ResponseError::Other) => 2,
        Error::NoResponse => 3,
        Error::Portal(_) => 4,
        Error::Zbus(_) => 5,
        Error::PortalNotFound(_) => 6,
        Error::RequiresVersion(..) => 7,
        Error::IO(_) => 8,
        _ => 9,
    }
}

/// The lines alone, for the window that comes after a crash.
pub fn lines() -> String {
    log().lines.iter().flat_map(|l| [l.as_str(), "\n"]).collect()
}

pub fn restore(lines: &str) {
    let mut log = log();
    lines.lines().for_each(|l| log.add(l.to_string()));
}

/// The whole file.
pub fn file() -> String {
    format!("SelfRemote log 1\nprogram: {PROGRAM} {}\nsystem: {}\nlanguage: {}\nsaved: {}\n---\n{}",
        crate::texts::VERSION, system::describe(), crate::texts::language_code(), Moment::now().iso(), lines())
}

/// Notes crashes by their place in the program. Their message could hold anything.
pub fn watch_crashes() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("");
        let (file, line) = info.location().map_or(("", 0), |l| (l.file(), l.line()));
        eprintln!("crash: {file}:{line}");
        note(Event::Crash { file, line, thread: name });
        if NEEDED.contains(&name) {
            HAS_CRASHED.store(true, Ordering::Release);
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRETS: [&str; 5] = ["123456789", "192.0.2.77", "help.example.org", "/home/erika/Steuer.pdf", "Kontoauszug - Bank"];

    #[test]
    fn nothing_private_gets_into_the_file() {
        for secret in SECRETS {
            note(Event::Encoder(secret));
            note(Event::Crash { file: secret, line: 123_456_789, thread: secret });
            note(Event::Crash { file: &format!("src/{secret}.rs"), line: 1, thread: secret });
            let error = ashpd::Error::Portal(ashpd::PortalError::Failed(secret.into()));
            problem(Problem::Portal, portal_code(&error));
            let (os, desktop) = (format!("ID={secret}\nVERSION_ID=\"{secret}\"\nNAME={secret}\n"), format!("{secret}:{secret}"));
            let system = system::describe_from(&os, secret, &desktop, true);
            assert!(!system.contains(secret), "{system}");
        }
        for code in [123_456_789, -123_456_789] {
            problem(Problem::Encoder, code);
        }
        let big = 123_456_789;
        note(Event::Picture(Pictures { fps: big, size: (big, big), kbps: big, sent: big, rtt: big }));
        compare(&Status::default(), &Status { phase: Phase::Asking, request: big, ..Status::default() });
        let file = file();
        for secret in SECRETS {
            assert!(!file.contains(secret), "{secret}");
        }
        assert!(file.contains("problem portal code=4") && file.contains("encoder other"));
    }

    #[test]
    fn looks_like_the_other_programs() {
        assert_eq!(Event::Picture(Pictures { fps: 60, size: (1920, 1080), kbps: 8000, sent: 90, rtt: 5 }).to_string(), "picture fps=60 size=1920x1080 kbps=8000 sent=90 rtt=5");
        assert_eq!(Event::Crash { file: "src/x11/mod.rs", line: 7, thread: "picture" }.to_string(), "problem crash in=x11/mod line=7 thread=picture");
        assert_eq!(Event::Ended(By::Browser).to_string(), "ended by=browser");
        assert!(file().starts_with("SelfRemote log 1\nprogram: help-linux "));
    }

    #[test]
    fn keeps_the_last_lines_and_counts_a_problem_once() {
        let mut log = Log { lines: VecDeque::new(), problems: Vec::new() };
        (0..MOST_LINES + 5).for_each(|i| log.add(i.to_string()));
        assert_eq!((log.lines.len(), log.lines[0].as_str()), (MOST_LINES, "5"));
        assert!(!log.is_repeated(Problem::Sound, 0) && log.is_repeated(Problem::Sound, 0) && !log.is_repeated(Problem::Sound, 1));
    }
}
