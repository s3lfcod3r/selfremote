//! Text goes both ways while control is allowed, received files are offered for pasting.
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::bridge::Bridge;

const LOOK: Duration = Duration::from_millis(500);
const MOST: usize = 1024 * 1024;
const COMMIT_PATIENCE: Duration = Duration::from_millis(500);

enum Command { Text(String, Sender<()>), Files(Vec<PathBuf>, Sender<()>), Stop }

pub struct Clipboard { commands: Sender<Command>, thread: Option<JoinHandle<()>> }

impl Clipboard {
    /// What the person copied before stays private: only changes from now on are sent.
    pub fn start(bridge: Arc<Bridge>) -> Self {
        let (commands, receiver) = channel();
        let thread = std::thread::Builder::new().name("clipboard".into()).spawn(move || {
            let Ok(mut board) = arboard::Clipboard::new() else {
                eprintln!("clipboard: not available");
                crate::log::problem(crate::log::Problem::Clipboard, 0);
                return;
            };
            let mut last = board.get_text().map(|t| hash(&t)).ok();
            loop {
                match receiver.recv_timeout(LOOK) {
                    Ok(Command::Text(text, done)) => {
                        last = Some(hash(&text));
                        let _ = board.set_text(text);
                        let _ = done.send(());
                    }
                    Ok(Command::Files(files, done)) => {
                        let _ = board.set().file_list(&files);
                        last = board.get_text().map(|t| hash(&t)).ok().or(last);
                        let _ = done.send(());
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let Ok(text) = board.get_text() else { continue };
                        let now = hash(&text);
                        if last.as_ref() != Some(&now) && !text.is_empty() && text.len() <= MOST {
                            bridge.send_clipboard(&now, &text);
                        }
                        last = Some(now);
                    }
                    Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Self { commands, thread: thread.ok() }
    }

    /// Returns once it is there: a paste often follows at once.
    pub fn set_text(&self, text: String) {
        if text.len() <= MOST {
            self.wait(|done| Command::Text(text, done));
        }
    }

    pub fn set_files(&self, files: Vec<PathBuf>) {
        self.wait(|done| Command::Files(files, done));
    }

    fn wait(&self, command: impl FnOnce(Sender<()>) -> Command) {
        let (done, wait) = channel();
        if self.commands.send(command(done)).is_ok() {
            let _ = wait.recv_timeout(COMMIT_PATIENCE);
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn hash(text: &str) -> String {
    Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect()
}
