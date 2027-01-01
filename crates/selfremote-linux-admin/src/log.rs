//! What happened, for a file the person can save. Kept in memory only.
//! An allowlist: only the words below and small numbers get in. Never pass on a text of the system or of a library.
use std::collections::VecDeque;
use std::fmt::{self, Display, Formatter};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::logic::event::Way;
use crate::system::{self, Moment};

/// The name of this program in the log and in the name of its file.
pub const PROGRAM: &str = "admin-linux";
const MOST_LINES: usize = 2000;
/// The same problem again and again is one line a minute.
const PROBLEM_PAUSE: Duration = Duration::from_secs(60);
/// The number of a computer has nine digits. Nothing that long gets through.
const MOST_CODE: i32 = 999_999;
const MOST_COUNT: u32 = 999_999;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Files, Terminal }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolState { Asked, On, Off }

/// The codes: key 1 = no key file, 2 = expired, 3 = other device, 4 = other server, 5 = not saved; storage an error number
/// of Linux; dialog see `dialog_code`; otherwise 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem { NoServer, Core, Key, Storage, Connect, NoAnswer, RateLimit, Decoder, Sound, Dialog, Save }

#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    Start,
    KeySaved,
    Connecting,
    Asked,
    Connected,
    Way(Way),
    Picture { fps: u32, size: (u32, u32), kbps: u32, rtt: u32 },
    Control(bool),
    Tool(Tool, ToolState),
    Interrupted,
    Resumed,
    /// The other computer restarts and is called again.
    Returning,
    Problem(Problem, i32),
    Crash { file: &'a str, line: u32 },
    Ended { by_person: bool },
}

/// The word itself if it is known. Everything else stays out.
pub fn known(word: &str, words: &[&'static str]) -> &'static str {
    words.iter().find(|w| **w == word).copied().unwrap_or("other")
}

const PARTS: [&str; 23] = [
    "block", "bridge", "comfort", "desk", "files", "log", "main", "save", "session", "session/assist", "sound", "store", "terminal", "video",
    "ui/mod", "ui/home", "ui/live", "ui/console", "ui/screen", "ui/assist", "ui/chat", "ui/facts", "ui/ink",
];

/// The part of the program a crash happened in.
fn part(file: &str) -> &'static str {
    if file.contains("/selfremote-core/src/") {
        return "core";
    }
    let name = file.strip_prefix("src/").and_then(|f| f.strip_suffix(".rs")).unwrap_or("");
    if name.starts_with("logic/") { "logic" } else { known(name, &PARTS) }
}

impl Display for Event<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let n = |v: u32| v.min(MOST_COUNT);
        match *self {
            Self::Start => f.write_str("start"),
            Self::KeySaved => f.write_str("key saved"),
            Self::Connecting => f.write_str("connecting"),
            Self::Asked => f.write_str("asked"),
            Self::Connected => f.write_str("connected"),
            Self::Way(way) => write!(f, "way {}", match way { Way::Lan => "lan", Way::Direct => "direct", Way::Relay => "relay" }),
            Self::Picture { fps, size, kbps, rtt } => write!(f, "picture fps={} size={}x{} kbps={} rtt={}", n(fps), n(size.0), n(size.1), n(kbps), n(rtt)),
            Self::Control(is_on) => write!(f, "control {}", if is_on { "on" } else { "off" }),
            Self::Tool(tool, state) => write!(f, "{} {}", match tool { Tool::Files => "files", Tool::Terminal => "terminal" },
                match state { ToolState::Asked => "asked", ToolState::On => "on", ToolState::Off => "off" }),
            Self::Interrupted => f.write_str("interrupted"),
            Self::Resumed => f.write_str("resumed"),
            Self::Returning => f.write_str("returning"),
            Self::Problem(kind, code) => write!(f, "problem {} code={}", match kind {
                Problem::NoServer => "no-server", Problem::Core => "core", Problem::Key => "key", Problem::Storage => "storage", Problem::Connect => "connect",
                Problem::NoAnswer => "no-answer", Problem::RateLimit => "rate-limit", Problem::Decoder => "decoder", Problem::Sound => "sound",
                Problem::Dialog => "dialog", Problem::Save => "save",
            }, code.clamp(-MOST_CODE, MOST_CODE)),
            Self::Crash { file, line } => write!(f, "problem crash in={} line={}", part(file), n(line)),
            Self::Ended { by_person } => write!(f, "ended by={}", if by_person { "person" } else { "lost" }),
        }
    }
}

struct Log { lines: VecDeque<String>, problems: Vec<(Problem, i32, Instant)> }

static LOG: Mutex<Log> = Mutex::new(Log { lines: VecDeque::new(), problems: Vec::new() });

fn log() -> MutexGuard<'static, Log> { LOG.lock().unwrap_or_else(PoisonError::into_inner) }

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

pub fn problem(kind: Problem, code: i32) { note(Event::Problem(kind, code)); }

/// The whole file.
pub fn file() -> String {
    let lines: String = log().lines.iter().flat_map(|l| [l.as_str(), "\n"]).collect();
    format!("SelfRemote log 1\nprogram: {PROGRAM} {}\nsystem: {}\nlanguage: {}\nsaved: {}\n---\n{lines}",
        crate::texts::VERSION, system::describe(), crate::texts::language_code(), Moment::now().iso())
}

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

/// Notes crashes by their place in the program. Their message could hold anything.
pub fn watch_crashes() {
    std::panic::set_hook(Box::new(|info| {
        let (file, line) = info.location().map_or(("", 0), |l| (l.file(), l.line()));
        eprintln!("crash: {file}:{line}");
        note(Event::Crash { file, line });
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_private_gets_into_the_file() {
        let secrets = ["123456789", "192.0.2.77", "help.example.org", "/home/erika/Steuer.pdf", "Kontoauszug - Bank"];
        for secret in secrets {
            note(Event::Crash { file: secret, line: 123_456_789 });
            note(Event::Crash { file: &format!("src/{secret}.rs"), line: 1 });
        }
        problem(Problem::Storage, 123_456_789);
        let big = 123_456_789;
        note(Event::Picture { fps: big, size: (big, big), kbps: big, rtt: big });
        let file = file();
        assert!(secrets.iter().all(|s| !file.contains(s)), "{file}");
        assert!(file.starts_with("SelfRemote log 1\nprogram: admin-linux ") && file.contains("problem storage code=999999"));
    }

    #[test]
    fn looks_like_the_other_programs() {
        assert_eq!(Event::Picture { fps: 60, size: (1920, 1080), kbps: 8000, rtt: 5 }.to_string(), "picture fps=60 size=1920x1080 kbps=8000 rtt=5");
        assert_eq!(Event::Tool(Tool::Terminal, ToolState::Asked).to_string(), "terminal asked");
        assert_eq!(Event::Crash { file: "src/ui/live.rs", line: 7 }.to_string(), "problem crash in=ui/live line=7");
    }
}
