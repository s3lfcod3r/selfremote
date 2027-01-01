//! The core, as far as a help program needs it. Every permission is decided there, not here.
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use selfremote_core::assist::Assist;
use selfremote_core::ffi::{self, SelfRemoteRuntime};
use serde::Deserialize;

const ANY_PORT: u16 = 1; // The core picks a free one; 0 would switch the internet part off.
const PIN_SPACE: usize = 32;
const KEY_FRAME: u8 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase { #[default] Ready, Asking, Running, Over }

/// What mouse and keyboard alone do not include. The numbers are those of the core.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool { Files = 1, Terminal = 2, /** facts about this computer */ Info = 3 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Network { #[default] Connecting, Reachable, Offline, Refused }

/// What the core reports, unpacked from one number.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Status {
    pub phase: Phase,
    pub control: bool,
    pub files_open: bool,
    pub terminal_open: bool,
    pub interrupted: bool,
    pub files_allowed: bool,
    pub terminal_allowed: bool,
    pub info_allowed: bool,
    pub network: Network,
    pub question: Option<Tool>,
    pub request: u32,
}

impl Status {
    pub fn unpack(bits: u64) -> Self {
        let has = |bit: u32| bits >> bit & 1 == 1;
        Self {
            phase: [Phase::Ready, Phase::Asking, Phase::Running, Phase::Over][(bits & 3) as usize],
            control: has(2),
            files_open: has(3),
            terminal_open: has(4),
            interrupted: has(5),
            files_allowed: has(6),
            terminal_allowed: has(7),
            info_allowed: has(13),
            network: [Network::Connecting, Network::Reachable, Network::Offline, Network::Refused][(bits >> 8 & 3) as usize],
            // A restart and administrator rights are not offered here, so nobody is asked about them.
            question: match bits >> 10 & 7 { 1 => Some(Tool::Files), 2 => Some(Tool::Terminal), 3 => Some(Tool::Info), _ => None },
            request: (bits >> 32) as u32,
        }
    }
}

/// A message from the other side, already let through by the core.
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct ControlEvent {
    #[serde(rename = "type")]
    pub kind: String,
    pub window_id: Option<u32>,
    pub bundle_id: Option<String>,
    pub x: f32,
    pub y: f32,
    pub event_type: i32,
    pub button: u32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub is_continuous: bool,
    pub key_code: Option<u32>,
    pub is_down: bool,
    pub is_repeat: bool,
    pub modifiers: u32,
    pub text: Option<String>,
    pub audio_enabled: Option<bool>,
    pub quality_mode: u32,
    pub max_long_edge: u32,
    pub max_fps: u32,
    pub max_bitrate_kbps: u32,
    pub link_mode: Option<String>,
    pub rtt_ms: Option<u32>,
    pub content_hash: Option<String>,
    pub clip_kind: i32,
    pub local_path: Option<String>,
    pub data_b64: Option<String>,
    pub assist: Option<Assist>,
}

pub enum FromCore {
    Control(Box<ControlEvent>),
    Status(String),
}

type Listener = Box<dyn Fn(FromCore) + Send + Sync>;

pub struct Bridge {
    runtime: *mut SelfRemoteRuntime,
}

// SAFETY: the functions of the core may be called from every thread.
unsafe impl Send for Bridge {}
unsafe impl Sync for Bridge {}

extern "C" fn on_control(context: *mut c_void, json: *const c_char) {
    // SAFETY: `context` is the leaked listener, `json` is valid during the call.
    let (listener, json) = unsafe { (&*(context as *const Listener), CStr::from_ptr(json)) };
    match serde_json::from_slice::<ControlEvent>(json.to_bytes()) {
        Ok(event) => listener(FromCore::Control(Box::new(event))),
        Err(error) => {
            eprintln!("message not understood: {error}");
            crate::log::problem(crate::log::Problem::Message, 0);
        }
    }
}

extern "C" fn on_status(context: *mut c_void, text: *const c_char) {
    // SAFETY: as above.
    let (listener, text) = unsafe { (&*(context as *const Listener), CStr::from_ptr(text)) };
    listener(FromCore::Status(text.to_string_lossy().into_owned()));
}

fn text(value: &str) -> CString {
    CString::new(value.replace('\0', "")).unwrap_or_default()
}

pub fn set_folders(folder: &std::path::Path) {
    let folder = text(&folder.to_string_lossy());
    // SAFETY: a valid string during the call.
    unsafe { ffi::selfremote_set_app_dirs(folder.as_ptr(), folder.as_ptr()) };
}

pub fn set_device_name(name: &str) {
    let name = text(name);
    // SAFETY: a valid string during the call.
    unsafe { ffi::selfremote_help_set_device_name(name.as_ptr()) };
}

impl Bridge {
    /// Starts the core. `listener` is called from its threads.
    pub fn start<T: Send + 'static>(events: Sender<T>, wrap: fn(FromCore) -> T) -> Option<Self> {
        // SAFETY: the pointer is checked and stays valid until Drop.
        let runtime = unsafe { ffi::selfremote_help_runtime_create() };
        if runtime.is_null() {
            return None;
        }
        let bridge = Self { runtime };
        let events = Mutex::new(events);
        let listener: Listener = Box::new(move |event| {
            if let Ok(events) = events.lock() {
                let _ = events.send(wrap(event));
            }
        });
        // Never freed: a callback may still be on its way after the end. It is a few bytes per number.
        let context = Box::into_raw(Box::new(listener)) as *mut c_void;
        let mut pin = [0 as c_char; PIN_SPACE];
        // SAFETY: runtime, buffer and context are valid.
        let port = unsafe {
            ffi::selfremote_start_host(runtime, ANY_PORT, pin.as_mut_ptr(), pin.len(), Some(on_control), None, Some(on_status), context)
        };
        (port != 0).then_some(bridge)
    }

    pub fn status(&self) -> Status {
        // SAFETY: the runtime lives as long as self. The same is true for every call below.
        Status::unpack(unsafe { ffi::selfremote_help_status(self.runtime) })
    }

    /// Nine digits, or empty while there is none.
    pub fn number(&self) -> String {
        #[derive(Deserialize)]
        struct Identity { #[serde(default)] device_code: String }
        unsafe {
            let json = ffi::selfremote_get_identity_json(self.runtime);
            if json.is_null() {
                return String::new();
            }
            let number = serde_json::from_slice::<Identity>(CStr::from_ptr(json).to_bytes()).map(|i| i.device_code);
            ffi::selfremote_free_string(json);
            number.unwrap_or_default()
        }
    }

    pub fn answer(&self, request: u32, allow: bool, control: bool) -> bool {
        let answer = match (allow, control) { (false, _) => 0, (true, false) => 1, (true, true) => 2 };
        unsafe { ffi::selfremote_help_answer(self.runtime, request, answer) == 0 }
    }

    pub fn set_control(&self, allowed: bool) {
        unsafe { ffi::selfremote_help_set_control(self.runtime, allowed) };
    }

    /// Answers the open question, or takes a permission back. A yes only counts while the question is open.
    pub fn set_tool(&self, tool: Tool, allowed: bool) -> bool {
        unsafe { ffi::selfremote_help_set_tool(self.runtime, tool as u8, allowed) == 0 }
    }

    /// False when nobody is there to hear it.
    pub fn send_assist(&self, assist: &Assist) -> bool {
        let Ok(json) = serde_json::to_string(assist) else { return false };
        let json = text(&json);
        unsafe { ffi::selfremote_send_assist_json(self.runtime, json.as_ptr()) == 0 }
    }

    pub fn send_picture(&self, window: u32, is_key: bool, time_us: u64, size: (u16, u16), data: &[u8]) -> i32 {
        const H264: u8 = 1;
        unsafe {
            ffi::selfremote_send_video_frame(self.runtime, H264, if is_key { KEY_FRAME } else { 0 }, window, time_us,
                size.0, size.1, data.as_ptr(), data.len())
        }
    }

    pub fn send_sound(&self, channels: u8, rate: u32, time_us: u64, data: &[u8]) {
        const AAC: u8 = 3;
        unsafe { ffi::selfremote_send_audio_frame(self.runtime, AAC, 0, channels, rate, time_us, data.as_ptr(), data.len()) };
    }

    pub fn send_voice(&self, data: &[u8]) {
        unsafe { ffi::selfremote_send_voice(self.runtime, data.as_ptr(), data.len()) };
    }

    /// 1 = this computer can talk, 2 = and its microphone is on.
    pub fn set_voice_state(&self, state: u32) {
        unsafe { ffi::selfremote_set_voice_state(self.runtime, state) };
    }

    pub fn send_pointer(&self, kind: &str, png: &[u8], hot: (f32, f32)) {
        let kind = text(kind);
        unsafe { ffi::selfremote_send_cursor_update(self.runtime, kind.as_ptr(), png.as_ptr(), png.len(), hot.0, hot.1) };
    }

    pub fn send_apps(&self, json: &str) {
        let json = text(json);
        unsafe { ffi::selfremote_send_app_list_json(self.runtime, json.as_ptr()) };
    }

    pub fn send_clipboard(&self, hash: &str, content: &str) {
        let (hash, content) = (text(hash), text(content));
        unsafe { ffi::selfremote_send_clipboard_text(self.runtime, hash.as_ptr(), content.as_ptr()) };
    }

    /// Ends the session at once and makes the number worthless.
    pub fn stop(&self) {
        unsafe { ffi::selfremote_stop_host(self.runtime) };
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        // SAFETY: nobody else has the pointer any more.
        unsafe {
            ffi::selfremote_stop_host(self.runtime);
            ffi::selfremote_runtime_destroy(self.runtime);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_what_the_core_reports() {
        let s = Status::unpack(2 | 1 << 2 | 1 << 6 | 1 << 8 | 2 << 10 | 77 << 32);
        assert_eq!((s.phase, s.control, s.files_allowed, s.terminal_allowed), (Phase::Running, true, true, false));
        assert_eq!((s.network, s.question, s.request), (Network::Reachable, Some(Tool::Terminal), 77));
        let s = Status::unpack(2 | 3 << 10 | 1 << 13);
        assert_eq!((s.question, s.info_allowed, s.terminal_allowed), (Some(Tool::Info), true, false));
        assert_eq!(Status::unpack(2 | 5 << 10).question, None, "never offered here");
    }

    #[test]
    fn reads_messages_with_missing_fields() {
        let event: ControlEvent = serde_json::from_str(r#"{"type":"mouse","window_id":5,"x":1.5,"y":2,"event_type":1,"button":1,"new":true}"#).unwrap();
        assert_eq!((event.kind.as_str(), event.window_id, event.button), ("mouse", Some(5), 1));
        let event: ControlEvent = serde_json::from_str(r#"{"type":"assist","assist":{"kind":"screen","id":3}}"#).unwrap();
        assert_eq!(event.assist, Some(Assist::Screen { id: 3 }));
    }
}
