//! A message from the computer that is helped, as the core hands it over in JSON.
use selfremote_core::assist::Assist;
use serde::Deserialize;

#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Place { pub label: String, pub path: String, pub kind: String }

#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Entry { pub name: String, pub path: String, pub is_dir: bool, pub is_symlink: bool, pub size: u64 }

/// The answer to a question about files; which part is filled depends on the question.
#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Listing {
    pub path_separator: Option<String>,
    pub roots: Option<Vec<Place>>,
    pub path: Option<String>,
    pub parent_path: Option<String>,
    pub entries: Option<Vec<Entry>>,
}

#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct AdminEvent {
    #[serde(rename = "type")]
    pub what: String,
    pub link_mode: Option<String>,
    pub rtt_ms: Option<u32>,
    pub peer_os: Option<String>,
    pub can_control: Option<bool>,
    pub clip_kind: Option<i32>,
    pub text: Option<String>,
    /// The shape of the pointer over there.
    pub kind: Option<String>,
    pub req_id: Option<u64>,
    pub ok: Option<bool>,
    pub error: Option<String>,
    pub result_json: Option<Listing>,
    pub transfer_id: Option<String>,
    pub total_bytes: Option<u64>,
    pub transferred_bytes: Option<u64>,
    pub state: Option<i32>,
    pub term_id: Option<u32>,
    pub data_b64: Option<String>,
    pub assist: Option<Assist>,
}

impl AdminEvent {
    pub fn decode(json: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(json).ok().filter(|event| !event.what.is_empty())
    }
}

/// How the pictures travel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Lan, Direct, Relay }

impl Way {
    pub fn named(mode: Option<&str>) -> Self {
        match mode { Some("wan_relay") => Self::Relay, Some("wan_direct") => Self::Direct, _ => Self::Lan }
    }
}

/// What kind of computer is on the other side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum System { Windows, Linux, Mac, Android }

impl System {
    pub fn named(name: &str) -> Self {
        let name = name.to_lowercase();
        let has = |word| name.contains(word);
        if has("android") { Self::Android } else if has("mac") || has("darwin") { Self::Mac } else if has("linux") { Self::Linux } else { Self::Windows }
    }

    /// Neither a phone nor a Mac offers a command line.
    pub fn has_terminal(self) -> bool { matches!(self, Self::Windows | Self::Linux) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_answers_and_ignores_what_is_new() {
        let json = r#"{"type":"fs_response","req_id":7,"ok":true,"error":"","result_json":{"path":"C:\\","entries":[{"name":"a","path":"C:\\a","is_dir":true,"is_symlink":false,"size":0,"modified_ms":1}]}}"#;
        let event = AdminEvent::decode(json.as_bytes()).unwrap();
        assert_eq!(event.req_id, Some(7));
        assert!(event.result_json.unwrap().entries.unwrap()[0].is_dir);
        assert_eq!(AdminEvent::decode(br#"{"type":"host_state","can_control":false}"#).unwrap().can_control, Some(false));
        let chat = AdminEvent::decode(br#"{"type":"assist","assist":{"kind":"text","text":"Hallo"}}"#).unwrap();
        assert_eq!(chat.assist, Some(Assist::Text { text: "Hallo".into() }));
        assert_eq!((AdminEvent::decode(b"[]"), AdminEvent::decode(b"{}")), (None, None));
    }

    #[test]
    fn knows_the_systems() {
        assert_eq!(["Windows 11", "macOS 15", "Linux", "Android 16"].map(System::named), [System::Windows, System::Mac, System::Linux, System::Android]);
        assert!(System::Windows.has_terminal() && !System::Android.has_terminal() && !System::Mac.has_terminal());
    }
}
