//! Which server this program belongs to and whose admin devices it accepts.
//!
//! Normally both are fixed while building. A program that was built with
//! SELFREMOTE_ANY_SERVER belongs to nobody at first: the server it is downloaded
//! from writes its address and public key into the file, and the program shows
//! that address to the person who opened it.

use std::net::IpAddr;
use std::str::FromStr;
use std::sync::OnceLock;

use iroh::PublicKey;

use crate::admin::ADMIN_ROOT_HEX;
use crate::identity::DEFAULT_COORD_URL;

/// Only such a build may be given a server. Every other keeps its own.
pub const TAKES_ANY: bool = option_env!("SELFREMOTE_ANY_SERVER").is_some();

static CHOSEN: OnceLock<(String, PublicKey)> = OnceLock::new();

/// Once per start, before the first connection.
pub fn choose(url: &str, root_hex: &str) -> bool {
    TAKES_ANY && parse(url, root_hex).is_some_and(|server| CHOSEN.set(server).is_ok())
}

/// False for a program that nobody has given a server yet.
pub fn is_known() -> bool {
    !TAKES_ANY || CHOSEN.get().is_some()
}

pub fn url() -> String {
    CHOSEN.get().map_or(DEFAULT_COORD_URL, |(url, _)| url.as_str()).to_string()
}

pub fn root() -> PublicKey {
    CHOSEN.get().map_or_else(
        || PublicKey::from_str(ADMIN_ROOT_HEX).expect("the root key is valid"),
        |(_, root)| *root,
    )
}

/// `https://name`, or `http://address:port` inside a private network.
fn parse(raw: &str, root_hex: &str) -> Option<(String, PublicKey)> {
    let url = reqwest::Url::parse(raw).ok()?;
    let host = url.host_str()?;
    let is_allowed = match url.scheme() {
        "https" => true,
        "http" => is_private(host),
        _ => false,
    };
    let is_plain = url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    if !is_allowed || !is_plain || crate::foreign::is_foreign_host(host) {
        return None;
    }
    let is_hex = root_hex.len() == 64 && root_hex.bytes().all(|b| b.is_ascii_hexdigit());
    let root = PublicKey::from_str(root_hex).ok().filter(|_| is_hex)?;
    Some((url.as_str().trim_end_matches('/').to_string(), root))
}

fn is_private(host: &str) -> bool {
    match host.parse() {
        Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_plain_addresses_with_a_valid_key() {
        for (raw, url) in [
            ("https://remote.example.net", "https://remote.example.net"),
            ("https://remote.example.net/", "https://remote.example.net"),
            ("http://192.168.7.2:8080", "http://192.168.7.2:8080"),
        ] {
            assert_eq!(parse(raw, ADMIN_ROOT_HEX).expect(raw).0, url);
        }
        for raw in [
            "",
            "remote.example.net",
            "http://remote.example.net",
            "http://203.0.113.5:8080",
            "ftp://192.168.7.2",
            "https://user@remote.example.net",
            "https://remote.example.net/path",
            "https://remote.example.net/?a=b",
            concat!("https://dns.iroh.", "link"),
        ] {
            assert!(parse(raw, ADMIN_ROOT_HEX).is_none(), "{raw}");
        }
        for root in ["", "00", &ADMIN_ROOT_HEX[1..], &"zz".repeat(32)] {
            assert!(parse("https://remote.example.net", root).is_none(), "{root}");
        }
    }

    #[test]
    fn a_normal_build_keeps_its_server() {
        assert!(!choose("https://remote.example.net", &"11".repeat(32)));
        assert_eq!(url(), DEFAULT_COORD_URL);
        assert_eq!(hex::encode(root().as_bytes()), ADMIN_ROOT_HEX);
        assert!(is_known());
    }
}
