//! The files of the other computer. It shows them only after the person there has allowed it; this part asks and waits.
//! Every task runs in a thread of its own and waits there for answers, so the window never does.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{json, Value};

use crate::log::{self, Tool, ToolState};
use crate::logic::event::{AdminEvent, Entry, Listing, Place};
use crate::logic::files::{free_name, is_asking, is_refused, join, local_name, sorted};
use crate::wire::Wire;

const REPLY_TIME: Duration = Duration::from_secs(20);
/// A running transfer reports several times a second. Long silence means it is dead.
const SILENCE: Duration = Duration::from_secs(40);
const ASK_AGAIN: Duration = Duration::from_secs(1);
const MOST_DEPTH: usize = 32;
const LINE_IS_GONE: &str = "line";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Note { #[default] None, Loading, Asking, Denied, NotShared, Lost }

#[derive(Clone, PartialEq, Debug)]
pub struct Job { pub id: String, pub name: String, pub done: u64, pub total: u64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Arrived(usize), Failed { failed: usize, all: usize } }

/// What the window shows.
#[derive(Clone, Default, Debug)]
pub struct View {
    pub places: Vec<Place>,
    pub folder: Option<Listing>,
    pub note: Note,
    pub jobs: Vec<Job>,
    pub outcome: Option<Outcome>,
    pub chosen: HashSet<String>,
    pub is_open: bool,
}

impl View {
    pub fn entries(&self) -> &[Entry] { self.folder.as_ref().and_then(|f| f.entries.as_deref()).unwrap_or(&[]) }
    pub fn path(&self) -> Option<&str> { self.folder.as_ref().and_then(|f| f.path.as_deref()) }
}

struct State { view: View, separator: String, is_asking: bool, logged: ToolState, round: u64 }

struct Inner {
    wire: Arc<dyn Wire>,
    state: Mutex<State>,
    replies: Mutex<HashMap<u64, Sender<AdminEvent>>>,
    transfers: Mutex<HashMap<String, Sender<AdminEvent>>>,
    last_request: AtomicU64,
    changed: Box<dyn Fn() + Send + Sync>,
}

#[derive(Clone)]
pub struct Files(Arc<Inner>);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> { value.lock().unwrap_or_else(PoisonError::into_inner) }

impl Files {
    pub fn new(wire: Arc<dyn Wire>, changed: impl Fn() + Send + Sync + 'static) -> Self {
        let state = State { view: View::default(), separator: "/".into(), is_asking: false, logged: ToolState::Off, round: 0 };
        Self(Arc::new(Inner {
            wire, state: Mutex::new(state), replies: Mutex::default(), transfers: Mutex::default(), last_request: AtomicU64::new(0), changed: Box::new(changed),
        }))
    }

    pub fn view(&self) -> View { lock(&self.0.state).view.clone() }

    pub fn open(&self) {
        let is_empty = self.0.change(|s| { s.view.is_open = true; s.view.places.is_empty() });
        if is_empty { self.ask_for_places(); }
    }

    /// Ends the waiting for an answer, not the transfers.
    pub fn close(&self) { self.0.change(|s| s.view.is_open = false); }

    /// The line is gone. Whatever runs has failed.
    pub fn interrupt(&self) {
        self.0.change(|s| {
            if s.view.note != Note::Denied && (!s.view.places.is_empty() || s.is_asking) { s.view.note = Note::Lost; }
            (s.view.places, s.view.folder) = (Vec::new(), None);
            s.view.chosen.clear();
            s.round += 1;
        });
        // Without its sender every waiting thread hears that the line is gone.
        lock(&self.0.replies).clear();
        lock(&self.0.transfers).clear();
    }

    /// True when the event belonged to the files.
    pub fn receive(&self, event: &AdminEvent) -> bool {
        match event.what.as_str() {
            "fs_response" => {
                let waiting = event.req_id.and_then(|id| lock(&self.0.replies).remove(&id));
                if let Some(waiting) = waiting { let _ = waiting.send(event.clone()); }
            }
            "fs_transfer_progress" => self.0.progress(event),
            _ => return false,
        }
        true
    }

    pub fn ask_for_places(&self) {
        self.look(|inner| {
            let answer = inner.allowed(json!({ "op": "get_roots" }))?;
            inner.change(|s| {
                s.separator = answer.path_separator.filter(|p| !p.is_empty()).unwrap_or_else(|| "/".into());
                (s.view.places, s.view.folder) = (answer.roots.unwrap_or_default(), None);
            });
            Ok(())
        });
    }

    pub fn show(&self, path: &str) {
        let path = path.to_string();
        self.look(move |inner| {
            let answer = inner.list(&path, true)?;
            inner.change(|s| s.view.folder = Some(answer));
            Ok(())
        });
    }

    pub fn go_back(&self) {
        let up = {
            let state = lock(&self.0.state);
            let path = state.view.path().map(str::to_string);
            state.view.folder.as_ref().and_then(|f| f.parent_path.clone()).filter(|up| !up.is_empty() && Some(up) != path.as_ref())
        };
        match up {
            Some(up) => self.show(&up),
            None => self.0.change(|s| { (s.view.folder, s.view.note) = (None, Note::None); s.view.chosen.clear(); }),
        }
    }

    pub fn choose(&self, path: &str) {
        self.0.change(|s| if !s.view.chosen.remove(path) { s.view.chosen.insert(path.into()); });
    }

    fn look(&self, work: impl FnOnce(&Inner) -> Result<(), String> + Send + 'static) {
        let round = self.0.change(|s| {
            if s.is_asking { return None; }
            (s.is_asking, s.view.note, s.view.outcome) = (true, Note::Loading, None);
            Some(s.round)
        });
        let Some(round) = round else { return };
        let inner = self.0.clone();
        std::thread::spawn(move || {
            let result = work(&inner);
            inner.change(|s| {
                s.is_asking = false;
                if s.round != round { return; }
                match result {
                    Ok(()) => { s.view.note = Note::None; s.view.chosen.clear(); s.log(ToolState::On); }
                    Err(reason) => s.fail(&reason),
                }
            });
        });
    }

    /// From this computer into the folder that is open. False when none is.
    pub fn send(&self, files: Vec<PathBuf>) -> bool {
        let (target, taken) = {
            let state = lock(&self.0.state);
            let Some(target) = state.view.path().map(str::to_string) else { return false };
            (target, state.view.entries().iter().map(|e| e.name.clone()).collect::<Vec<_>>())
        };
        let (this, folder) = (self.clone(), target.clone());
        let mut taken = taken;
        self.move_all(files, move |inner, file| {
            let name = file.file_name().ok_or("name")?.to_string_lossy();
            let name = free_name(&name, taken.iter().map(String::as_str));
            taken.push(name.clone());
            inner.upload(&file, &folder, &name, 0)
        }, move || if this.view().path() == Some(&target) { this.show(&target) });
        true
    }

    pub fn fetch_chosen(&self, target: PathBuf) {
        let view = self.view();
        let wanted: Vec<Entry> = view.entries().iter().filter(|e| view.chosen.contains(&e.path)).cloned().collect();
        self.move_all(wanted, move |inner, entry| {
            let taken: Vec<String> = std::fs::read_dir(&target).map_err(|e| e.to_string())?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
            let name = free_name(&local_name(&entry.name), taken.iter().map(String::as_str));
            inner.download(&entry, &target.join(name), 0)
        }, || {});
    }

    pub fn cancel(&self, id: &str) {
        self.0.wire.cancel_transfer(id);
        lock(&self.0.transfers).remove(id);
    }

    /// One after the other, so that the picture keeps its share of the line.
    fn move_all<T: Send + 'static>(&self, all: Vec<T>, mut work: impl FnMut(&Inner, T) -> Result<(), String> + Send + 'static, finally: impl FnOnce() + Send + 'static) {
        if all.is_empty() {
            return;
        }
        self.0.change(|s| s.view.outcome = None);
        let inner = self.0.clone();
        std::thread::spawn(move || {
            let count = all.len();
            let failed = all.into_iter().filter_map(|one| work(&inner, one).err()).count();
            finally();
            inner.change(|s| s.view.outcome = Some(if failed > 0 { Outcome::Failed { failed, all: count } } else { Outcome::Arrived(count) }));
        });
    }
}

impl State {
    fn fail(&mut self, reason: &str) {
        if reason == LINE_IS_GONE {
            self.view.note = Note::Lost;
        } else if self.view.places.is_empty() || is_refused(reason) || is_asking(reason) {
            // Without any place nothing was ever open there, whatever the words are.
            (self.view.places, self.view.folder, self.view.note) = (Vec::new(), None, Note::Denied);
            self.log(ToolState::Off);
        } else {
            self.view.note = Note::NotShared;
        }
    }

    fn log(&mut self, next: ToolState) {
        if std::mem::replace(&mut self.logged, next) != next { log::note(log::Event::Tool(Tool::Files, next)); }
    }
}

impl Inner {
    fn change<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
        let result = work(&mut lock(&self.state));
        (self.changed)();
        result
    }

    fn next_request(&self) -> u64 { self.last_request.fetch_add(1, Ordering::Relaxed) + 1 }

    fn ask(&self, mut question: Value) -> Result<Listing, String> {
        let (id, (sender, answer)) = (self.next_request(), channel());
        question["req_id"] = id.into();
        lock(&self.replies).insert(id, sender);
        if !self.wire.ask_files(&question) {
            lock(&self.replies).remove(&id);
            return Err(LINE_IS_GONE.into());
        }
        let event = answer.recv_timeout(REPLY_TIME).map_err(|error| {
            lock(&self.replies).remove(&id);
            if error == RecvTimeoutError::Disconnected { LINE_IS_GONE } else { "no-answer" }.to_string()
        })?;
        if event.ok == Some(true) { Ok(event.result_json.unwrap_or_default()) } else { Err(event.error.unwrap_or_default()) }
    }

    /// Repeats the question while the person there still thinks. Closing the panel ends the waiting.
    fn allowed(&self, question: Value) -> Result<Listing, String> {
        loop {
            match self.ask(question.clone()) {
                Err(reason) if is_asking(&reason) && lock(&self.state).view.is_open => {
                    self.change(|s| { s.view.note = Note::Asking; s.log(ToolState::Asked); });
                    std::thread::sleep(ASK_AGAIN);
                }
                result => return result,
            }
        }
    }

    fn list(&self, path: &str, may_wait: bool) -> Result<Listing, String> {
        let question = json!({ "op": "list_dir", "path": path, "show_hidden": false });
        let mut answer = if may_wait { self.allowed(question) } else { self.ask(question) }?;
        answer.entries = Some(sorted(answer.entries.unwrap_or_default()));
        Ok(answer)
    }

    fn upload(&self, file: &Path, folder: &str, name: &str, depth: usize) -> Result<(), String> {
        if depth >= MOST_DEPTH {
            return Err("depth".into());
        }
        let separator = lock(&self.state).separator.clone();
        let target = join(folder, name, &separator);
        // What the person picked may be a link, what lies inside a folder is only taken when it is real.
        let kind = if depth == 0 { std::fs::metadata(file) } else { std::fs::symlink_metadata(file) }.map_err(|e| e.to_string())?;
        if kind.is_dir() {
            self.ask(json!({ "op": "mkdir", "path": target }))?;
            for inner in std::fs::read_dir(file).map_err(|e| e.to_string())? {
                let inner = inner.map_err(|e| e.to_string())?;
                self.upload(&inner.path(), &target, &inner.file_name().to_string_lossy(), depth + 1)?;
            }
        } else if kind.is_file() {
            self.transfer(name, None, |id| self.wire.upload(id, file, &target))?;
        }
        Ok(())
    }

    fn download(&self, entry: &Entry, target: &Path, depth: usize) -> Result<(), String> {
        if depth >= MOST_DEPTH {
            return Err("depth".into());
        }
        if !entry.is_dir {
            let request = self.next_request();
            return self.transfer(&entry.name, Some(request), |id| self.wire.download(id, request, &entry.path, target));
        }
        let inside = self.list(&entry.path, false)?;
        std::fs::create_dir(target).map_err(|e| e.to_string())?;
        let mut taken: Vec<String> = Vec::new();
        for inner in inside.entries.unwrap_or_default().iter().filter(|e| !e.is_symlink) {
            let name = free_name(&local_name(&inner.name), taken.iter().map(String::as_str));
            self.download(inner, &target.join(&name), depth + 1)?;
            taken.push(name);
        }
        Ok(())
    }

    /// `request`: the other side answers a request for a file only when it refuses or begins.
    fn transfer(&self, name: &str, request: Option<u64>, start: impl FnOnce(&str) -> bool) -> Result<(), String> {
        let (id, (sender, news)) = (uuid::Uuid::new_v4().to_string(), channel());
        if let Some(request) = request { lock(&self.replies).insert(request, sender.clone()); }
        lock(&self.transfers).insert(id.clone(), sender);
        self.change(|s| s.view.jobs.push(Job { id: id.clone(), name: name.into(), done: 0, total: 0 }));
        let result = if start(&id) { self.follow(&id, &news) } else { Err(LINE_IS_GONE.into()) };
        lock(&self.transfers).remove(&id);
        if let Some(request) = request { lock(&self.replies).remove(&request); }
        self.change(|s| s.view.jobs.retain(|j| j.id != id));
        result
    }

    fn follow(&self, id: &str, news: &std::sync::mpsc::Receiver<AdminEvent>) -> Result<(), String> {
        let mut quiet = Duration::ZERO;
        loop {
            match news.recv_timeout(ASK_AGAIN) {
                Ok(event) if event.what == "fs_response" => {
                    quiet = Duration::ZERO;
                    if event.ok != Some(true) { return Err(event.error.unwrap_or_default()); }
                }
                Ok(event) => {
                    quiet = Duration::ZERO;
                    match event.state { Some(0) => return Ok(()), Some(3 | 4) => return Err(event.error.unwrap_or_default()), _ => {} }
                }
                Err(_) => {
                    quiet += ASK_AGAIN;
                    // Cancelled or the line is gone: then nobody waits under this name any more.
                    if !lock(&self.transfers).contains_key(id) {
                        return Err("cancelled".into());
                    }
                    if quiet >= SILENCE {
                        self.wire.cancel_transfer(id);
                        return Err("silence".into());
                    }
                }
            }
        }
    }

    fn progress(&self, event: &AdminEvent) {
        let Some(id) = &event.transfer_id else { return };
        let Some(waiting) = lock(&self.transfers).get(id).cloned() else { return };
        self.change(|s| if let Some(job) = s.view.jobs.iter_mut().find(|j| &j.id == id) {
            (job.done, job.total) = (event.transferred_bytes.unwrap_or(0), event.total_bytes.unwrap_or(0));
        });
        let _ = waiting.send(event.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    use std::time::Instant;

    /// Another computer with one folder "/d" that holds "a.txt", "../../evil" and the folder "sub".
    #[derive(Default)]
    struct Fake { files: OnceLock<Files>, questions: Mutex<Vec<String>>, asks_first: AtomicU64, answers: Mutex<bool> }

    impl Fake {
        fn tell(&self, json: Value) {
            let (files, event) = (self.files.get().unwrap().clone(), AdminEvent::decode(json.to_string().as_bytes()).unwrap());
            std::thread::spawn(move || files.receive(&event));
        }
    }

    impl Wire for Fake {
        fn ask_files(&self, q: &Value) -> bool {
            lock(&self.questions).push(format!("{} {}", q["op"].as_str().unwrap(), q["path"].as_str().unwrap_or("")));
            let entry = |name: &str, is_dir: bool| json!({ "name": name, "path": format!("/d/{name}"), "is_dir": is_dir });
            let result = match (q["op"].as_str().unwrap(), q["path"].as_str()) {
                ("get_roots", _) => json!({ "path_separator": "/", "roots": [{ "label": "d", "path": "/d", "kind": "home" }] }),
                ("list_dir", Some("/d")) => json!({ "path": "/d", "parent_path": "/", "entries": [entry("a.txt", false), entry("../../evil", false), entry("sub", true)] }),
                ("list_dir", Some("/d/sub")) => json!({ "path": "/d/sub", "entries": [{ "name": "b", "path": "/d/sub/b" }, { "name": "link", "path": "/x", "is_symlink": true }] }),
                _ => json!({}),
            };
            let must_ask = self.asks_first.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok();
            if must_ask {
                self.tell(json!({ "type": "fs_response", "req_id": q["req_id"], "ok": false, "error": "awaiting-consent" }));
            } else if !*lock(&self.answers) {
                self.tell(json!({ "type": "fs_response", "req_id": q["req_id"], "ok": true, "result_json": result }));
            }
            true
        }
        fn upload(&self, id: &str, _: &Path, to: &str) -> bool {
            lock(&self.questions).push(format!("upload {to}"));
            self.tell(json!({ "type": "fs_transfer_progress", "transfer_id": id, "state": 0 }));
            true
        }
        fn download(&self, id: &str, _: u64, from: &str, to: &Path) -> bool {
            std::fs::write(to, from).unwrap();
            self.tell(json!({ "type": "fs_transfer_progress", "transfer_id": id, "state": 0 }));
            true
        }
        fn cancel_transfer(&self, _: &str) {}
        fn open_terminal(&self, _: u32, _: (usize, usize)) -> bool { false }
        fn write_terminal(&self, _: u32, _: &str) {}
        fn resize_terminal(&self, _: u32, _: (usize, usize)) {}
        fn close_terminal(&self, _: u32) {}
        fn credit_terminal(&self, _: u32, _: usize) {}
    }

    fn start(asks_first: u64) -> (Arc<Fake>, Files) {
        let fake = Arc::new(Fake { asks_first: asks_first.into(), ..Default::default() });
        let files = Files::new(fake.clone(), || {});
        let _ = fake.files.set(files.clone());
        (fake, files)
    }

    fn until(files: &Files, what: impl Fn(&View) -> bool) -> View {
        let start = Instant::now();
        loop {
            let view = files.view();
            if what(&view) { return view; }
            assert!(start.elapsed() < Duration::from_secs(8), "{view:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("selfremote-files-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        folder
    }

    #[test]
    fn waits_for_the_permission_and_fetches_into_the_chosen_folder_only() {
        let (_, files) = start(1);
        files.open();
        until(&files, |v| v.note == Note::Asking);
        until(&files, |v| v.note == Note::None && v.places.len() == 1);
        files.show("/d");
        let view = until(&files, |v| v.path() == Some("/d") && v.note == Note::None);
        assert_eq!(view.entries()[0].name, "sub");
        view.entries().iter().for_each(|e| files.choose(&e.path));
        let outer = folder();
        let target = outer.join("one/two");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("a.txt"), "mine").unwrap();
        files.fetch_chosen(target.clone());
        assert_eq!(until(&files, |v| v.outcome.is_some()).outcome, Some(Outcome::Arrived(3)));
        assert_eq!(std::fs::read_to_string(target.join("a.txt")).unwrap(), "mine");
        assert!(target.join("a (2).txt").is_file() && target.join(".._.._evil").is_file() && target.join("sub/b").is_file());
        assert!(!target.join("sub/link").exists() && std::fs::read_dir(&outer).unwrap().count() == 1);
        std::fs::remove_dir_all(outer).unwrap();
    }

    #[test]
    fn sends_folders_without_replacing_anything() {
        let (fake, files) = start(0);
        assert!(!files.send(vec!["/tmp/x".into()]), "no folder is open");
        files.open();
        until(&files, |v| v.places.len() == 1 && v.note == Note::None);
        files.show("/d");
        until(&files, |v| v.path().is_some() && v.note == Note::None);
        let source = folder();
        std::fs::create_dir(source.join("sub")).unwrap();
        for name in ["a.txt", "sub/c"] { std::fs::write(source.join(name), "x").unwrap(); }
        assert!(files.send(vec![source.join("a.txt"), source.join("sub"), source.join("missing")]));
        assert_eq!(until(&files, |v| v.outcome.is_some()).outcome, Some(Outcome::Failed { failed: 1, all: 3 }));
        let asked = lock(&fake.questions).clone();
        for line in ["upload /d/a (2).txt", "mkdir /d/sub (2)", "upload /d/sub (2)/c"] { assert!(asked.iter().any(|q| q == line), "{asked:?}"); }
        std::fs::remove_dir_all(source).unwrap();
    }

    #[test]
    fn a_lost_line_ends_the_waiting() {
        let (fake, files) = start(0);
        *lock(&fake.answers) = true;
        files.open();
        until(&files, |_| !lock(&fake.questions).is_empty());
        files.interrupt();
        assert_eq!(until(&files, |v| v.note == Note::Lost).places.len(), 0);
    }
}
