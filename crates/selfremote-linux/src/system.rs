//! The computer in a few known words, and the local time. For the log.
use std::mem::MaybeUninit;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::log::known;

const SYSTEMS: [&str; 34] = [
    "almalinux", "alpine", "arch", "bazzite", "cachyos", "centos", "debian", "deepin", "elementary", "endeavouros", "fedora", "garuda", "gentoo",
    "kali", "linuxmint", "manjaro", "mx", "neon", "nixos", "nobara", "opensuse-leap", "opensuse-tumbleweed", "pop", "raspbian", "rhel", "rocky",
    "solus", "steamos", "tuxedo", "ubuntu", "void", "zorin", "ultramarine", "ol",
];
const DESKTOPS: [&str; 16] = [
    "GNOME", "KDE", "XFCE", "X-Cinnamon", "MATE", "LXQt", "LXDE", "Unity", "Budgie", "Pantheon", "COSMIC", "Deepin", "sway", "Hyprland", "ubuntu", "pop",
];

pub fn is_wayland() -> bool {
    decide_wayland(std::env::var("XDG_SESSION_TYPE").ok().as_deref(), std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()))
}

fn decide_wayland(session: Option<&str>, has_socket: bool) -> bool {
    match session {
        Some("wayland") => true,
        Some("x11") => false,
        _ => has_socket,
    }
}

/// "Linux 6.12 x64 debian 13 GNOME wayland"
pub fn describe() -> String {
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    describe_from(&read("/etc/os-release"), &read("/proc/sys/kernel/osrelease"), &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(), is_wayland())
}

pub fn describe_from(os: &str, kernel: &str, desktop: &str, is_wayland: bool) -> String {
    let field = |name: &str| os.lines().find_map(|l| l.strip_prefix(name)).unwrap_or("").trim_matches('"');
    let desktop = desktop.split(':').map(|d| known(d, &DESKTOPS)).rfind(|d| *d != "other").unwrap_or("other");
    format!("Linux {} x64 {} {} {desktop} {}", version(kernel), known(field("ID="), &SYSTEMS), version(field("VERSION_ID=")), if is_wayland { "wayland" } else { "x11" })
}

/// The first two parts, and only if they look like a version and not like an address.
fn version(text: &str) -> String {
    let digits = |part: &str| part.chars().take_while(char::is_ascii_digit).collect::<String>();
    let mut parts = text.trim().split('.').map(digits);
    match (parts.next().filter(|p| (1..=2).contains(&p.len())), parts.next().filter(|p| (1..=2).contains(&p.len()))) {
        (Some(a), Some(b)) => format!("{a}.{b}"),
        (Some(a), None) => a,
        _ => "?".into(),
    }
}

pub struct Moment { local: libc::tm, millis: u32 }

impl Moment {
    pub fn now() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let seconds = now.as_secs() as libc::time_t;
        let mut local = MaybeUninit::<libc::tm>::zeroed();
        // SAFETY: both pointers are valid, and a tm of zeros is valid as well.
        let local = unsafe {
            libc::localtime_r(&seconds, local.as_mut_ptr());
            local.assume_init()
        };
        Self { local, millis: now.subsec_millis() }
    }

    fn day(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.local.tm_year + 1900, self.local.tm_mon + 1, self.local.tm_mday)
    }

    fn time(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.local.tm_hour, self.local.tm_min, self.local.tm_sec)
    }

    /// 2026-12-31 17:01:02.123
    pub fn stamp(&self) -> String {
        format!("{} {}.{:03}", self.day(), self.time(), self.millis)
    }

    /// 2026-12-31T17:05:12+01:00
    pub fn iso(&self) -> String {
        let minutes = self.local.tm_gmtoff / 60;
        let sign = if minutes < 0 { '-' } else { '+' };
        format!("{}T{}{sign}{:02}:{:02}", self.day(), self.time(), minutes.abs() / 60, minutes.abs() % 60)
    }

    /// 2026-12-31-1705
    pub fn for_name(&self) -> String {
        format!("{}-{:02}{:02}", self.day(), self.local.tm_hour, self.local.tm_min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_system_in_known_words() {
        let os = "PRETTY_NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"24.04\"\n";
        assert_eq!(describe_from(os, "6.8.0-51-generic\n", "ubuntu:GNOME", true), "Linux 6.8 x64 ubuntu 24.04 GNOME wayland");
        assert_eq!(describe_from("ID=mine\n", "secret", "", false), "Linux ? x64 other ? other x11");
        assert_eq!((version("6.12.100"), version("203.0.113.5"), version("43")), ("6.12".into(), "?".into(), "43".into()));
    }

    #[test]
    fn times_have_the_agreed_form() {
        let now = Moment::now();
        assert_eq!((now.stamp().len(), now.iso().len(), now.for_name().len()), (23, 25, 15));
    }

    #[test]
    fn knows_the_kind_of_desktop() {
        assert!(decide_wayland(Some("wayland"), false));
        assert!(!decide_wayland(Some("x11"), true));
        assert!(decide_wayland(Some("tty"), true));
        assert!(!decide_wayland(None, false));
    }
}
