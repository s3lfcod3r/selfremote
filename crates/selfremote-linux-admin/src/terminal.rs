//! The command line of the other computer. It opens only after the person there has allowed it; this part asks and waits.
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;

use crate::log::{self, Tool, ToolState};
use crate::logic::event::AdminEvent;
use crate::logic::files::is_asking;
use crate::logic::terminal::Screen;
use crate::wire::Wire;

const ASK_AGAIN: Duration = Duration::from_secs(1);
const MOST_UNSEEN: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note { None, Loading, Asking, Denied, Ended, Lost }

pub struct Terminal {
    wire: Arc<dyn Wire>,
    pub note: Note,
    pub is_open: bool,
    pub screen: Screen,
    /// Grows with every change, so that the window knows when to draw.
    pub version: u64,
    id: u32,
    is_running: bool,
    unseen: usize,
    ask_at: Option<Instant>,
    logged: ToolState,
}

impl Terminal {
    pub fn new(wire: Arc<dyn Wire>) -> Self {
        Self { wire, note: Note::None, is_open: false, screen: Screen::new(80, 24), version: 0, id: 0, is_running: false, unseen: 0, ask_at: None, logged: ToolState::Off }
    }

    pub fn open(&mut self) {
        self.is_open = true;
        if !self.is_running { self.start(); }
    }

    pub fn close(&mut self) {
        self.is_open = false;
        if self.is_running { self.wire.close_terminal(self.id); }
        (self.is_running, self.ask_at) = (false, None);
        self.go(Note::None, ToolState::Off);
    }

    pub fn start(&mut self) {
        let (cols, rows) = self.screen.size();
        self.screen = Screen::new(cols, rows);
        self.note = Note::Loading;
        self.ask();
    }

    pub fn interrupt(&mut self) {
        self.ask_at = None;
        if self.is_running || matches!(self.note, Note::Asking | Note::Loading) {
            self.is_running = false;
            self.go(Note::Lost, ToolState::Off);
        }
    }

    /// The person there still thinks: asks again after a moment.
    pub fn tick(&mut self, now: Instant) {
        if self.ask_at.is_some_and(|at| now >= at) { self.ask(); }
    }

    /// True when the event belonged to the command line.
    pub fn receive(&mut self, event: &AdminEvent) -> bool {
        let is_mine = event.term_id == Some(self.id);
        match event.what.as_str() {
            "term_open_resp" => if is_mine { self.opened(event) },
            "term_data" => {
                let data = event.data_b64.as_ref().filter(|_| is_mine).and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok());
                if let Some(data) = data { self.show(&data); }
            }
            "term_close" => if is_mine && self.is_running {
                self.is_running = false;
                self.go(Note::Ended, ToolState::Off);
            },
            _ => return false,
        }
        true
    }

    pub fn write(&mut self, text: &str) {
        if self.is_running {
            self.wire.write_terminal(self.id, text);
        } else if text == "\r" && matches!(self.note, Note::Ended | Note::Lost | Note::Denied) {
            self.start();
        }
    }

    pub fn resize(&mut self, size: (usize, usize)) {
        if size != self.screen.size() {
            self.screen.resize(size.0, size.1);
            self.version += 1;
            if self.is_running { self.wire.resize_terminal(self.id, self.screen.size()); }
        }
    }

    fn ask(&mut self) {
        (self.id, self.unseen, self.ask_at) = (self.id.wrapping_add(1), 0, None);
        if !self.wire.open_terminal(self.id, self.screen.size()) { self.go(Note::Lost, ToolState::Off); }
    }

    fn opened(&mut self, event: &AdminEvent) {
        if event.ok == Some(true) {
            if !self.is_open { return self.wire.close_terminal(self.id); }
            self.is_running = true;
            self.go(Note::None, ToolState::On);
        } else if is_asking(event.error.as_deref().unwrap_or("")) && self.is_open {
            self.ask_at = Some(Instant::now() + ASK_AGAIN);
            self.go(Note::Asking, ToolState::Asked);
        } else if self.is_open {
            self.go(Note::Denied, ToolState::Off);
        }
    }

    fn show(&mut self, data: &[u8]) {
        self.screen.feed(data);
        for reply in self.screen.take_replies() { self.wire.write_terminal(self.id, &reply); }
        self.unseen += data.len();
        if self.unseen >= MOST_UNSEEN { self.wire.credit_terminal(self.id, std::mem::take(&mut self.unseen)); }
        self.version += 1;
    }

    fn go(&mut self, note: Note, state: ToolState) {
        self.note = note;
        self.version += 1;
        if std::mem::replace(&mut self.logged, state) != state { log::note(log::Event::Tool(Tool::Terminal, state)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Vec<String>>);

    impl Wire for Fake {
        fn ask_files(&self, _: &serde_json::Value) -> bool { false }
        fn upload(&self, _: &str, _: &Path, _: &str) -> bool { false }
        fn download(&self, _: &str, _: u64, _: &str, _: &Path) -> bool { false }
        fn cancel_transfer(&self, _: &str) {}
        fn open_terminal(&self, id: u32, _: (usize, usize)) -> bool { self.0.lock().unwrap().push(format!("open {id}")); true }
        fn write_terminal(&self, id: u32, text: &str) { self.0.lock().unwrap().push(format!("write {id} {text}")); }
        fn resize_terminal(&self, id: u32, size: (usize, usize)) { self.0.lock().unwrap().push(format!("size {id} {size:?}")); }
        fn close_terminal(&self, id: u32) { self.0.lock().unwrap().push(format!("close {id}")); }
        fn credit_terminal(&self, id: u32, bytes: usize) { self.0.lock().unwrap().push(format!("credit {id} {bytes}")); }
    }

    fn event(json: serde_json::Value) -> AdminEvent { AdminEvent::decode(json.to_string().as_bytes()).unwrap() }

    #[test]
    fn asks_until_it_is_allowed_and_notices_the_end() {
        let fake = Arc::new(Fake::default());
        let mut terminal = Terminal::new(fake.clone());
        terminal.open();
        terminal.receive(&event(serde_json::json!({ "type": "term_open_resp", "term_id": 1, "ok": false, "error": "awaiting-consent" })));
        assert_eq!(terminal.note, Note::Asking);
        terminal.write("x");
        terminal.tick(Instant::now());
        terminal.tick(Instant::now() + ASK_AGAIN);
        terminal.receive(&event(serde_json::json!({ "type": "term_open_resp", "term_id": 2, "ok": true })));
        assert_eq!(terminal.note, Note::None);
        let data = base64::engine::general_purpose::STANDARD.encode("hi");
        terminal.receive(&event(serde_json::json!({ "type": "term_data", "term_id": 1, "data_b64": data })));
        assert_eq!(terminal.screen.text(0, 0, 80), "", "an old one does not count");
        terminal.receive(&event(serde_json::json!({ "type": "term_data", "term_id": 2, "data_b64": data })));
        assert_eq!(terminal.screen.text(0, 0, 80), "hi");
        terminal.write("ls\r");
        terminal.resize((100, 30));
        terminal.receive(&event(serde_json::json!({ "type": "term_close", "term_id": 2 })));
        assert_eq!(terminal.note, Note::Ended);
        terminal.close();
        assert_eq!(*fake.0.lock().unwrap(), ["open 1", "open 2", "write 2 ls\r", "size 2 (100, 30)"]);
    }

    #[test]
    fn a_late_yes_opens_nothing() {
        let fake = Arc::new(Fake::default());
        let mut terminal = Terminal::new(fake.clone());
        terminal.open();
        terminal.close();
        terminal.receive(&event(serde_json::json!({ "type": "term_open_resp", "term_id": 1, "ok": true })));
        assert_eq!((terminal.note, fake.0.lock().unwrap().last().unwrap().as_str()), (Note::None, "close 1"));
    }
}
