//! The file that unlocks this program. Everything that can be said without the key of the server is said here, so that
//! the person learns what is wrong. Whether the signature is genuine is decided by the core alone.

pub const MOST_BYTES: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyFile { Plausible, NotAKey, Expired, OtherDevice }

pub fn judge(bytes: &[u8], device: &str, now_ms: u64) -> KeyFile {
    let Some(text) = std::str::from_utf8(bytes).ok().filter(|_| bytes.len() <= MOST_BYTES) else { return KeyFile::NotAKey };
    // A backup of the server's own key is no key file: it must never lie on a device like this one.
    let parts: Vec<&str> = text.trim().split('.').collect();
    let &["v1", owner, expires, signature] = parts.as_slice() else { return KeyFile::NotAKey };
    let Some(expires) = expires.parse::<u64>().ok().filter(|_| is_hex(owner, 64) && is_hex(signature, 128)) else { return KeyFile::NotAKey };
    if !owner.eq_ignore_ascii_case(device) {
        return KeyFile::OtherDevice;
    }
    if expires > now_ms { KeyFile::Plausible } else { KeyFile::Expired }
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    fn key(version: &str, device: &str, expires: &str, signature: usize) -> Vec<u8> {
        format!("{version}.{device}.{expires}.{}\n", "c".repeat(signature)).into_bytes()
    }

    #[test]
    fn tells_what_is_wrong_with_a_file() {
        let device = "ab".repeat(32);
        let good = "1900000000000";
        assert_eq!(judge(&key("v1", &device, good, 128), &device, NOW), KeyFile::Plausible);
        assert_eq!(judge(&key("v1", &device.to_uppercase(), good, 128), &device, NOW), KeyFile::Plausible);
        assert_eq!(judge(&key("v1", &device, "1700000000000", 128), &device, NOW), KeyFile::Expired);
        assert_eq!(judge(&key("v1", &"cd".repeat(32), good, 128), &device, NOW), KeyFile::OtherDevice);
        let foreign = [
            key("v2", &device, good, 128), key("v1", "abc", good, 128), key("v1", &device, "soon", 128), key("v1", &device, good, 10),
            // The bare key of a server must be refused before the core sees it.
            device.clone().into_bytes(), format!("{{\"root\":\"{device}\"}}").into_bytes(), vec![0xFF, 0xFE], vec![], vec![65; 5000],
        ];
        for file in foreign {
            assert_eq!(judge(&file, &device, NOW), KeyFile::NotAKey);
        }
    }
}
