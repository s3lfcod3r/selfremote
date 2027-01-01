//! The core written in Rust, built without the part that lets others in. There is one for the whole run of the program.
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use selfremote_core::assist::Assist;
use selfremote_core::ffi;
use serde::Deserialize;

use crate::logic::event::AdminEvent;
use crate::logic::keyplan::Stroke;
use crate::logic::news::News;
use crate::logic::picture::Quality;

pub const WHOLE_SCREEN: u32 = 0x7FFF_FF00;
const SCREEN_APP: &str = "__openuu_full_desktop__";
/// A folder that can never exist: files that somebody sends without being asked have nowhere to go.
const NOWHERE: &str = "/dev/null";
const KEY_PICTURE: u8 = 1;
const HEVC: u8 = 2;

/// What one connection reports. Everything comes on threads of the core; the memory is only valid during the call.
pub trait Listener: Send + Sync {
    fn news(&self, news: News);
    fn event(&self, event: AdminEvent);
    fn picture(&self, picture: Packet);
    fn sound(&self, sound: Sound);
}

/// `screen`: in points of the other screen.
pub struct Packet<'a> { pub data: &'a [u8], pub is_hevc: bool, pub is_key: bool, pub window: u32, pub screen: (f32, f32) }

pub struct Sound<'a> { pub data: &'a [u8], pub codec: u8, pub flags: u8, pub channels: u8, pub rate: u32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unlock { Done, WrongFile, NotSaved, Broken }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mouse { Move, Down, Up, Drag }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Click { pub kind: Mouse, pub at: (f32, f32), pub button: u32, pub count: u32, pub held: u32 }

pub struct Core { runtime: *mut ffi::SelfRemoteRuntime, line: Mutex<Option<&'static Line>> }

// SAFETY: the core locks inside, its functions may be called from any thread.
unsafe impl Send for Core {}
unsafe impl Sync for Core {}

/// A zero in the middle would cut the text short, so it is left out.
fn text(content: &str) -> CString {
    CString::new(content.replace('\0', "")).unwrap_or_default()
}

/// The box itself stays forever: a late call of the core must still find it. Its listener goes when the line is over.
struct Line(Mutex<Option<Arc<dyn Listener>>>);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> { value.lock().unwrap_or_else(PoisonError::into_inner) }

struct Probe(Box<dyn FnOnce(String) + Send>);

impl Core {
    /// Once per start. `folder` holds the key of this device. The server was set before.
    pub fn start(folder: &Path, device: &str) -> Option<Self> {
        let (folder, nowhere, device) = (text(folder.to_str()?), text(NOWHERE), text(device));
        // SAFETY: all strings are valid during the calls.
        unsafe {
            if ffi::selfremote_set_app_dirs(folder.as_ptr(), nowhere.as_ptr()) != 0 {
                return None;
            }
            let runtime = ffi::selfremote_runtime_create_with_dir(device.as_ptr(), folder.as_ptr());
            if runtime.is_null() {
                return None;
            }
            ffi::selfremote_start_discovery(runtime);
            Some(Self { runtime, line: Mutex::new(None) })
        }
    }

    /// What the owner of the server enters to unlock this program (not secret), and whether that has happened.
    pub fn identity(&self) -> (String, bool) {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Identity { endpoint_id: String, is_admin_device: bool }
        // SAFETY: the runtime lives as long as self; the text is given back after reading. The same is true below.
        unsafe {
            let json = ffi::selfremote_get_identity_json(self.runtime);
            if json.is_null() {
                return Default::default();
            }
            let identity = serde_json::from_slice::<Identity>(CStr::from_ptr(json).to_bytes()).unwrap_or_default();
            ffi::selfremote_free_string(json);
            (identity.endpoint_id, identity.is_admin_device)
        }
    }

    /// The core checks the signature of the server and keeps a genuine certificate.
    pub fn unlock(&self, file: &Path) -> Unlock {
        let Some(path) = file.to_str().map(text) else { return Unlock::Broken };
        match unsafe { ffi::selfremote_admin_enroll(self.runtime, path.as_ptr()) } {
            0 => Unlock::Done,
            -2 | -3 => Unlock::WrongFile,
            -4 => Unlock::NotSaved,
            _ => Unlock::Broken,
        }
    }

    pub fn probe(&self, query: &str, done: impl FnOnce(String) + Send + 'static) {
        let (query, context) = (text(query), Box::into_raw(Box::new(Probe(Box::new(done)))));
        unsafe {
            if ffi::selfremote_probe_devices_online(self.runtime, query.as_ptr(), Some(on_probe), context.cast()) != 0 {
                drop(Box::from_raw(context));
            }
        }
    }

    /// Ends what was there before. False when the core does not even try.
    pub fn connect(&self, number: &str, listener: Arc<dyn Listener>) -> bool {
        let line: &'static Line = Box::leak(Box::new(Line(Mutex::new(Some(listener)))));
        self.give_up(Some(line));
        let context: *mut c_void = std::ptr::from_ref(line).cast_mut().cast();
        let (number, pin) = (text(number), text(""));
        unsafe {
            ffi::selfremote_set_audio_callback(self.runtime, Some(on_sound), context);
            ffi::selfremote_connect_smart(self.runtime, number.as_ptr(), 0, pin.as_ptr(), Some(on_event), Some(on_picture), Some(on_status), context) == 0
        }
    }

    pub fn disconnect(&self) {
        unsafe { ffi::selfremote_disconnect(self.runtime) };
        self.give_up(None);
    }

    fn give_up(&self, next: Option<&'static Line>) {
        let before = std::mem::replace(&mut *lock(&self.line), next);
        // Dropped outside of the lock: it may hold a lot.
        let listener = before.and_then(|line| lock(&line.0).take());
        drop(listener);
    }

    pub fn start_screen(&self) {
        let app = text(SCREEN_APP);
        unsafe { ffi::selfremote_start_remote_session(self.runtime, app.as_ptr(), WHOLE_SCREEN) };
    }

    pub fn stop_screen(&self) { unsafe { ffi::selfremote_stop_remote_session(self.runtime, WHOLE_SCREEN) }; }
    pub fn request_apps(&self) { unsafe { ffi::selfremote_request_app_list(self.runtime) }; }
    pub fn ask_host_state(&self) { unsafe { ffi::selfremote_ask_host_state(self.runtime) }; }
    pub fn request_key(&self, window: u32) { unsafe { ffi::selfremote_request_keyframe(self.runtime, window) }; }
    pub fn set_sound(&self, is_on: bool) { unsafe { ffi::selfremote_send_audio_control(self.runtime, is_on, false) }; }

    pub fn set_quality(&self, quality: Quality, is_hevc: bool) {
        let w = quality.wish();
        unsafe { ffi::selfremote_send_stream_quality(self.runtime, w.mode, w.long_edge, w.fps, w.kbps, is_hevc, !is_hevc) };
    }

    pub fn mouse(&self, window: u32, click: Click) {
        let kind = match click.kind { Mouse::Move => 0, Mouse::Down => 1, Mouse::Up => 2, Mouse::Drag => 3 };
        unsafe { ffi::selfremote_send_mouse_event(self.runtime, window, click.at.0, click.at.1, kind, click.button, click.count, click.held) };
    }

    pub fn scroll(&self, window: u32, at: (f32, f32), by: (f32, f32), is_precise: bool, held: u32) {
        unsafe { ffi::selfremote_send_scroll_event(self.runtime, window, at.0, at.1, by.0, by.1, is_precise, held) };
    }

    pub fn key(&self, window: u32, stroke: Stroke, is_down: bool, is_repeat: bool) {
        unsafe { ffi::selfremote_send_key_event(self.runtime, window, stroke.key, is_down, is_repeat, stroke.held) };
    }

    pub fn write(&self, window: u32, content: &str) {
        let content = text(content);
        unsafe { ffi::selfremote_send_text_commit(self.runtime, window, content.as_ptr()) };
    }

    pub fn clipboard(&self, hash: &str, content: &str) {
        let (hash, content) = (text(hash), text(content));
        unsafe { ffi::selfremote_send_clipboard_text(self.runtime, hash.as_ptr(), content.as_ptr()) };
    }

    /// False when there is no line.
    pub fn send_assist(&self, assist: &Assist) -> bool {
        let Ok(json) = serde_json::to_string(assist) else { return false };
        let json = text(&json);
        unsafe { ffi::selfremote_send_assist_json(self.runtime, json.as_ptr()) == 0 }
    }

    /// Nobody answers such a call. True when it went out into this network.
    pub fn wake(&self, mac: &str) -> bool {
        let mac = text(mac);
        unsafe { ffi::selfremote_wake(mac.as_ptr()) == 0 }
    }

    pub fn ask_files(&self, question: &serde_json::Value) -> bool {
        let question = text(&question.to_string());
        unsafe { ffi::selfremote_fs_request_json(self.runtime, question.as_ptr()) == 0 }
    }

    pub fn upload(&self, id: &str, from: &Path, to: &str) -> bool {
        let Some(from) = from.to_str().map(text) else { return false };
        let (id, to) = (text(id), text(to));
        unsafe { ffi::selfremote_fs_upload_file(self.runtime, id.as_ptr(), from.as_ptr(), to.as_ptr(), 0) == 0 }
    }

    pub fn download(&self, id: &str, request: u64, from: &str, to: &Path) -> bool {
        let Some(to) = to.to_str().map(text) else { return false };
        let (id, from) = (text(id), text(from));
        unsafe { ffi::selfremote_fs_download_file(self.runtime, request, id.as_ptr(), from.as_ptr(), to.as_ptr(), 0) == 0 }
    }

    pub fn cancel_transfer(&self, id: &str) {
        let id = text(id);
        unsafe { ffi::selfremote_fs_cancel_transfer(self.runtime, id.as_ptr()) };
    }

    pub fn open_terminal(&self, id: u32, (cols, rows): (usize, usize)) -> bool {
        let usual = text("");
        unsafe { ffi::selfremote_term_open(self.runtime, id, cols as u32, rows as u32, usual.as_ptr(), usual.as_ptr()) == 0 }
    }

    pub fn write_terminal(&self, id: u32, content: &str) {
        unsafe { ffi::selfremote_term_write(self.runtime, id, content.as_ptr(), content.len()) };
    }

    pub fn resize_terminal(&self, id: u32, (cols, rows): (usize, usize)) {
        unsafe { ffi::selfremote_term_resize(self.runtime, id, cols as u32, rows as u32) };
    }

    pub fn close_terminal(&self, id: u32) { unsafe { ffi::selfremote_term_close(self.runtime, id) }; }

    /// The other side only goes on when this one has shown what came before.
    pub fn credit_terminal(&self, id: u32, bytes: usize) {
        unsafe { ffi::selfremote_term_send_credit(self.runtime, id, bytes as u32) };
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // SAFETY: nobody else has the pointer any more.
        unsafe {
            ffi::selfremote_disconnect(self.runtime);
            ffi::selfremote_runtime_destroy(self.runtime);
        }
    }
}

/// SAFETY (all callbacks): `context` is a `Line` that is never freed, and the core keeps the data valid during the call.
fn listener(context: *mut c_void) -> Option<Arc<dyn Listener>> {
    unsafe { context.cast::<Line>().as_ref() }.and_then(|line| lock(&line.0).clone())
}

fn bytes<'a>(data: *const u8, length: usize) -> Option<&'a [u8]> {
    (!data.is_null() && length > 0).then(|| unsafe { std::slice::from_raw_parts(data, length) })
}

extern "C" fn on_probe(context: *mut c_void, answer: *const c_char) {
    if context.is_null() || answer.is_null() {
        return;
    }
    // SAFETY: made in `probe`, and the core answers once.
    let probe = unsafe { Box::from_raw(context.cast::<Probe>()) };
    (probe.0)(unsafe { CStr::from_ptr(answer) }.to_string_lossy().into_owned());
}

extern "C" fn on_status(context: *mut c_void, status: *const c_char) {
    if let Some(listener) = listener(context).filter(|_| !status.is_null()) {
        listener.news(News::read(&unsafe { CStr::from_ptr(status) }.to_string_lossy()));
    }
}

extern "C" fn on_event(context: *mut c_void, json: *const c_char) {
    let Some(listener) = listener(context).filter(|_| !json.is_null()) else { return };
    if let Some(event) = AdminEvent::decode(unsafe { CStr::from_ptr(json) }.to_bytes()) {
        listener.event(event);
    }
}

#[allow(clippy::too_many_arguments)]
extern "C" fn on_picture(context: *mut c_void, codec: u8, flags: u8, window: u32, _time: u64, width: u16, height: u16, data: *const u8, length: usize) {
    let (Some(listener), Some(data), 1..=HEVC) = (listener(context), bytes(data, length), codec) else { return };
    // The header counts two for every point.
    let screen = (f32::from(width) / 2.0, f32::from(height) / 2.0);
    listener.picture(Packet { data, is_hevc: codec == HEVC, is_key: flags & KEY_PICTURE != 0, window, screen });
}

#[allow(clippy::too_many_arguments)]
extern "C" fn on_sound(context: *mut c_void, codec: u8, flags: u8, channels: u8, rate: u32, _time: u64, data: *const u8, length: usize) {
    if let (Some(listener), Some(data)) = (listener(context), bytes(data, length)) {
        listener.sound(Sound { data, codec, flags, channels, rate });
    }
}
