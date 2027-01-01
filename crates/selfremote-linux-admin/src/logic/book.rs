//! "My computers", kept in one file next to the key of this device.
use std::collections::HashSet;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use selfremote_core::assist::normal_mac;
use serde::{Deserialize, Serialize};

use super::files::natural;

/// Nine digits in groups of three.
pub const DIGITS: usize = 9;
/// Network addresses of one computer.
pub const MOST_MACS: usize = 4;
const MOST_DEVICES: usize = 500;
const MOST_LETTERS: usize = 60;
const MOST_BYTES: u64 = 1024 * 1024;

pub fn digits(text: &str) -> String { text.chars().filter(char::is_ascii_digit).take(DIGITS).collect() }
pub fn is_complete(text: &str) -> bool { digits(text).len() == DIGITS }

pub fn shown(text: &str) -> String {
    let digits: Vec<char> = digits(text).chars().collect();
    digits.chunks(3).map(|group| group.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub number: String,
    /// Addresses a call to wake up goes to. Only own computers have them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macs: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Book { devices: Vec<Device> }

impl Book {
    pub fn devices(&self) -> &[Device] { &self.devices }

    /// None when the file exists but cannot be used. It must not be overwritten then.
    pub fn read(file: &Path) -> Option<Self> {
        let open = match std::fs::File::open(file) {
            Ok(open) => open,
            Err(error) => return (error.kind() == ErrorKind::NotFound).then(Self::default),
        };
        let mut bytes = Vec::new();
        open.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok().filter(|length| *length as u64 <= MOST_BYTES)?;
        let devices: Vec<Device> = serde_json::from_slice(&bytes).ok()?;
        Some(Self { devices: devices.into_iter().filter(|d| is_complete(&d.number) && !d.id.is_empty()).collect() })
    }

    /// Only for this user, and never half written.
    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        let fresh = file.with_extension("new");
        match std::fs::remove_file(&fresh) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut open = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&fresh)?;
        open.write_all(&serde_json::to_vec(&self.devices)?)?;
        open.sync_all()?;
        std::fs::rename(&fresh, file)
    }

    /// The same number stays one entry and gets the new name.
    pub fn saving(&self, name: &str, number: &str, id: &str) -> Option<Self> {
        let (name, number) = (plain(name), digits(number));
        if number.len() != DIGITS || name.is_empty() {
            return None;
        }
        let mut devices = self.devices.clone();
        match devices.iter().position(|d| d.number == number) {
            Some(at) => devices[at].name = name,
            None if devices.len() >= MOST_DEVICES => return None,
            None => devices.push(Device { id: id.into(), name, number, macs: Vec::new() }),
        }
        devices.sort_by(|a, b| natural(&a.name, &b.name));
        Some(Self { devices })
    }

    /// None when there is nothing new to keep.
    pub fn remembering(&self, number: &str, macs: &[String]) -> Option<Self> {
        let macs: Vec<String> = macs.iter().filter_map(|m| normal_mac(m)).take(MOST_MACS).collect();
        let at = self.devices.iter().position(|d| d.number == number && !macs.is_empty() && d.macs != macs)?;
        let mut devices = self.devices.clone();
        devices[at].macs = macs;
        Some(Self { devices })
    }

    pub fn removing(&self, id: &str) -> Self {
        Self { devices: self.devices.iter().filter(|d| d.id != id).cloned().collect() }
    }

    pub fn name_of(&self, number: &str) -> Option<&str> {
        let number = digits(number);
        self.devices.iter().find(|d| d.number == number).map(|d| d.name.as_str())
    }

    /// The question for the core: who is online?
    pub fn query(&self) -> String {
        let list: Vec<_> = self.devices.iter().map(|d| serde_json::json!({ "id": d.id, "target": d.number, "endpoint_id": "" })).collect();
        serde_json::Value::Array(list).to_string()
    }
}

fn plain(name: &str) -> String {
    let line: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.trim().chars().take(MOST_LETTERS).collect()
}

/// Ids of the computers that can be reached.
pub fn online(answer: &str) -> Option<HashSet<String>> {
    #[derive(Deserialize)]
    struct Found { id: String, online: bool }
    let all: Vec<Found> = serde_json::from_str(answer).ok()?;
    Some(all.into_iter().filter(|f| f.online).map(|f| f.id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn numbers_in_groups() {
        assert_eq!((shown("123456789"), shown("12 34-5"), digits("1234567890123")), ("123 456 789".into(), "123 45".into(), "123456789".into()));
        assert!(is_complete(" 123 456 789 "));
        assert!(!is_complete("12345678٩"), "only the digits a server gives out");
    }

    #[test]
    fn keeps_computers() {
        let file = std::env::temp_dir().join(format!("book-{}.json", uuid::Uuid::new_v4()));
        assert_eq!(Book::read(&file), Some(Book::default()));
        let book = Book::default().saving(" Küche\n2 ", "123 456 789", "a").unwrap().saving("Büro", "987654321", "b").unwrap();
        assert_eq!((book.saving("x", "12", "c"), book.saving("  ", "111111111", "c")), (None, None));
        assert_eq!(book.devices().iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Büro", "Küche 2"]);
        book.write(&file).unwrap();
        book.write(&file).unwrap();
        assert_eq!(Book::read(&file).as_ref(), Some(&book));
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(book.saving("Neu", "987654321", "c").unwrap().devices().len(), 2, "the same number stays one entry");
        assert_eq!((book.name_of("123 456 789"), book.removing("a").devices().len()), (Some("Küche 2"), 1));
        std::fs::write(&file, "{broken").unwrap();
        assert_eq!(Book::read(&file), None, "a broken file must not be taken for an empty one");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn remembers_how_to_wake_a_computer() {
        let old: Vec<Device> = serde_json::from_str(r#"[{"id":"a","name":"Küche","number":"123456789"}]"#).unwrap();
        let book = Book { devices: old };
        let macs = ["AA-BB-CC-DD-EE-FF".to_string(), "x".into()];
        let next = book.remembering("123456789", &macs).unwrap();
        assert_eq!(next.devices()[0].macs, ["aa:bb:cc:dd:ee:ff"]);
        assert_eq!((next.remembering("123456789", &macs), next.remembering("123456789", &[]), book.remembering("111111111", &macs)), (None, None, None));
        assert_eq!(next.saving("Neu", "123456789", "b").unwrap().devices()[0].macs.len(), 1, "a new name keeps them");
    }

    #[test]
    fn who_is_online() {
        let answer = r#"[{"id":"a","online":true,"via":"wan"},{"id":"b","online":false,"via":"offline"}]"#;
        assert_eq!(online(answer), Some(HashSet::from(["a".to_string()])));
        assert_eq!(online("no"), None);
    }
}
