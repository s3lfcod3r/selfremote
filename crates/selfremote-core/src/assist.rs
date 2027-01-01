//! Chat, drawing on the other screen, choice of a screen, and the three things a
//! person is asked about separately: facts about the computer, a restart, and
//! administrator rights. JSON for the apps and the browser, see `Assist` in the
//! protocol. Everything from the other side is cut to a sensible size here.

use serde::{Deserialize, Serialize};

use crate::protocol::pb::{self, assist::Kind};

pub const MAX_TEXT: usize = 2_000;
const MAX_NAME: usize = 120;
/// x and y of 256 places.
const MAX_POINTS: usize = 512;
const MAX_LIST: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// What this computer offers. Nobody is asked about that.
    Host,
    Info,
    Restart,
    Elevate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The person is being asked.
    Waiting,
    Denied,
    /// Another question is on the screen.
    Busy,
    Done,
    Failed,
    Unsupported,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_main: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Disk {
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub system: String,
    pub computer: String,
    pub processor: String,
    pub memory_bytes: u64,
    pub memory_free_bytes: u64,
    pub disks: Vec<Disk>,
    pub running_s: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Assist {
    Host {
        #[serde(default)]
        can_chat: bool,
        #[serde(default)]
        can_draw: bool,
        #[serde(default)]
        can_info: bool,
        #[serde(default)]
        can_restart: bool,
        #[serde(default)]
        can_elevate: bool,
        #[serde(default)]
        is_elevated: bool,
        #[serde(default)]
        screens: Vec<Screen>,
        /// Id of the screen that is being shown.
        #[serde(default)]
        screen: u32,
        /// Network cards that can wake this computer, only from an own computer.
        #[serde(default)]
        wake_macs: Vec<String>,
    },
    Ask {
        what: What,
    },
    Answer {
        what: What,
        outcome: Outcome,
        /// After a restart the computer comes back with this number.
        #[serde(default)]
        number: String,
        #[serde(default)]
        facts: Option<Facts>,
    },
    Text {
        text: String,
    },
    /// x, y, x, y … between 0 and 1 of the picture. The same id continues a line.
    Stroke {
        #[serde(default)]
        id: u32,
        #[serde(default)]
        points: Vec<f32>,
        #[serde(default)]
        done: bool,
        /// Takes everything off the screen.
        #[serde(default)]
        clear: bool,
    },
    Screen {
        id: u32,
    },
}

/// Without control characters except line breaks, and not too long.
fn clean(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect()
}

fn line(text: &str) -> String {
    clean(text, MAX_NAME).replace('\n', " ")
}

fn what_to_pb(what: What) -> i32 {
    let what = match what {
        What::Host => pb::AssistWhat::Host,
        What::Info => pb::AssistWhat::Info,
        What::Restart => pb::AssistWhat::Restart,
        What::Elevate => pb::AssistWhat::Elevate,
    };
    what as i32
}

pub fn what(value: i32) -> Option<What> {
    Some(match pb::AssistWhat::try_from(value).ok()? {
        pb::AssistWhat::Host => What::Host,
        pb::AssistWhat::Info => What::Info,
        pb::AssistWhat::Restart => What::Restart,
        pb::AssistWhat::Elevate => What::Elevate,
    })
}

const OUTCOMES: [Outcome; 6] = [
    Outcome::Waiting, Outcome::Denied, Outcome::Busy, Outcome::Done, Outcome::Failed, Outcome::Unsupported,
];

fn clean_points(points: &[f32]) -> Vec<f32> {
    if points.len() % 2 != 0 || points.iter().any(|p| !p.is_finite()) {
        return Vec::new();
    }
    points.iter().take(MAX_POINTS).map(|p| p.clamp(0.0, 1.0)).collect()
}

impl Assist {
    pub fn answer(what: What, outcome: Outcome) -> Self {
        Self::Answer { what, outcome, number: String::new(), facts: None }
    }

    pub fn to_pb(&self) -> pb::Assist {
        let kind = match self {
            Self::Host { can_chat, can_draw, can_info, can_restart, can_elevate, is_elevated, screens, screen, wake_macs } => {
                Kind::Host(pb::AssistHost {
                    can_chat: *can_chat,
                    can_draw: *can_draw,
                    can_info: *can_info,
                    can_restart: *can_restart,
                    can_elevate: *can_elevate,
                    is_elevated: *is_elevated,
                    screens: screens
                        .iter()
                        .take(MAX_LIST)
                        .map(|s| pb::AssistScreen {
                            id: s.id,
                            name: line(&s.name),
                            width: s.width,
                            height: s.height,
                            is_main: s.is_main,
                        })
                        .collect(),
                    screen: *screen,
                    wake_macs: wake_macs.iter().take(MAX_LIST).map(|m| line(m)).collect(),
                })
            }
            Self::Ask { what } => Kind::Ask(what_to_pb(*what)),
            Self::Answer { what, outcome, number, facts } => Kind::Answer(pb::AssistAnswer {
                what: what_to_pb(*what),
                outcome: OUTCOMES.iter().position(|o| o == outcome).unwrap_or(0) as u32,
                number: line(number),
                facts: facts.as_ref().map(|f| pb::AssistFacts {
                    system: line(&f.system),
                    computer: line(&f.computer),
                    processor: line(&f.processor),
                    memory_bytes: f.memory_bytes,
                    memory_free_bytes: f.memory_free_bytes,
                    disks: f
                        .disks
                        .iter()
                        .take(MAX_LIST)
                        .map(|d| pb::AssistDisk {
                            name: line(&d.name),
                            total_bytes: d.total_bytes,
                            free_bytes: d.free_bytes,
                        })
                        .collect(),
                    running_s: f.running_s,
                }),
            }),
            Self::Text { text } => Kind::Text(clean(text, MAX_TEXT)),
            Self::Stroke { id, points, done, clear } => Kind::Stroke(pb::AssistStroke {
                id: *id,
                points: clean_points(points),
                done: *done,
                clear: *clear,
            }),
            Self::Screen { id } => Kind::Screen(*id),
        };
        pb::Assist { kind: Some(kind) }
    }

    /// None when the other side sent something this version does not know.
    pub fn from_pb(assist: &pb::Assist) -> Option<Self> {
        Some(match assist.kind.as_ref()? {
            Kind::Host(h) => Self::Host {
                can_chat: h.can_chat,
                can_draw: h.can_draw,
                can_info: h.can_info,
                can_restart: h.can_restart,
                can_elevate: h.can_elevate,
                is_elevated: h.is_elevated,
                screens: h
                    .screens
                    .iter()
                    .take(MAX_LIST)
                    .map(|s| Screen { id: s.id, name: line(&s.name), width: s.width, height: s.height, is_main: s.is_main })
                    .collect(),
                screen: h.screen,
                wake_macs: h.wake_macs.iter().take(MAX_LIST).filter_map(|m| normal_mac(m)).collect(),
            },
            Kind::Ask(value) => Self::Ask { what: what(*value)? },
            Kind::Answer(a) => Self::Answer {
                what: what(a.what)?,
                outcome: *OUTCOMES.get(a.outcome as usize)?,
                number: a.number.chars().filter(char::is_ascii_digit).take(9).collect(),
                facts: a.facts.as_ref().map(|f| Facts {
                    system: line(&f.system),
                    computer: line(&f.computer),
                    processor: line(&f.processor),
                    memory_bytes: f.memory_bytes,
                    memory_free_bytes: f.memory_free_bytes,
                    disks: f
                        .disks
                        .iter()
                        .take(MAX_LIST)
                        .map(|d| Disk { name: line(&d.name), total_bytes: d.total_bytes, free_bytes: d.free_bytes })
                        .collect(),
                    running_s: f.running_s,
                }),
            },
            Kind::Text(text) => Self::Text { text: clean(text, MAX_TEXT) },
            Kind::Stroke(s) => Self::Stroke { id: s.id, points: clean_points(&s.points), done: s.done, clear: s.clear },
            Kind::Screen(id) => Self::Screen { id: *id },
        })
    }
}

/// `aa:bb:cc:dd:ee:ff`, or None when it is no usable address of a network card.
pub fn normal_mac(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if !raw.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | '.')) {
        return None;
    }
    let digits: String = raw.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_lowercase();
    if digits.len() != 12 || digits == "000000000000" || digits == "ffffffffffff" {
        return None;
    }
    Some(digits.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back(json: &str) -> String {
        let assist: Assist = serde_json::from_str(json).unwrap();
        serde_json::to_string(&Assist::from_pb(&assist.to_pb()).unwrap()).unwrap()
    }

    #[test]
    fn every_kind_survives_the_way() {
        for json in [
            r#"{"kind":"host","can_chat":true,"can_draw":true,"can_info":true,"can_restart":false,"can_elevate":true,"is_elevated":false,"screens":[{"id":2,"name":"DELL","width":1920,"height":1080,"is_main":true}],"screen":2,"wake_macs":["aa:bb:cc:dd:ee:0f"]}"#,
            r#"{"kind":"ask","what":"restart"}"#,
            r#"{"kind":"answer","what":"info","outcome":"done","number":"","facts":{"system":"Windows 11","computer":"PC","processor":"x","memory_bytes":16,"memory_free_bytes":8,"disks":[{"name":"C:","total_bytes":10,"free_bytes":3}],"running_s":60}}"#,
            r#"{"kind":"answer","what":"elevate","outcome":"unsupported","number":"","facts":null}"#,
            r#"{"kind":"text","text":"Hallo\nÜber"}"#,
            r#"{"kind":"stroke","id":4,"points":[0.5,0.25],"done":true,"clear":false}"#,
            r#"{"kind":"screen","id":3}"#,
        ] {
            assert_eq!(there_and_back(json), json);
        }
    }

    #[test]
    fn what_the_other_side_sends_is_cut() {
        let long = Assist::Text { text: format!("\u{7}{}", "x".repeat(MAX_TEXT * 2)) };
        assert!(matches!(Assist::from_pb(&long.to_pb()), Some(Assist::Text { text }) if text == "x".repeat(MAX_TEXT)));
        let stroke = |points: Vec<f32>| {
            let pb = pb::Assist { kind: Some(Kind::Stroke(pb::AssistStroke { points, ..Default::default() })) };
            match Assist::from_pb(&pb) { Some(Assist::Stroke { points, .. }) => points, other => panic!("{other:?}") }
        };
        assert_eq!(stroke(vec![-3.0, 7.0]), [0.0, 1.0]);
        assert!(stroke(vec![f32::NAN, 0.5]).is_empty() && stroke(vec![0.5]).is_empty());
        assert_eq!(stroke(vec![0.5; 9_000]).len(), MAX_POINTS);
        assert!(Assist::from_pb(&pb::Assist { kind: Some(Kind::Ask(99)) }).is_none());
        assert!(Assist::from_pb(&pb::Assist { kind: None }).is_none());
    }

    #[test]
    fn recognises_network_cards() {
        assert_eq!(normal_mac(" AA-BB-CC-DD-EE-0F ").as_deref(), Some("aa:bb:cc:dd:ee:0f"));
        assert_eq!(normal_mac("aabb.ccdd.ee0f").as_deref(), Some("aa:bb:cc:dd:ee:0f"));
        for bad in ["", "aa:bb", "00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff", "aa:bb:cc:dd:ee:0f:11", "aa:bb:cc:dd:ee:0f;reboot"] {
            assert!(normal_mac(bad).is_none(), "{bad}");
        }
    }
}
