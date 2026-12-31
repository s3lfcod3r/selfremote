//! The last bytes of this file. Empty after building; the server a person downloads the program
//! from writes its address and public key there (container/src/server-block.js).
use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LENGTH: usize = 512;
const MARK: &str = "SELFREMOTE-SERVER-1\n";

/// The file the person has downloaded, not the program inside of it.
pub fn own_file() -> PathBuf {
    std::env::var_os("APPIMAGE").map_or_else(|| PathBuf::from("/proc/self/exe"), PathBuf::from)
}

/// Address and public key, or None while the block is empty.
pub fn read(file: &Path) -> Option<(String, String)> {
    let mut file = File::open(file).ok()?;
    file.seek(SeekFrom::End(-(LENGTH as i64))).ok()?;
    let mut bytes = [0u8; LENGTH];
    file.read_exact(&mut bytes).ok()?;
    parse(std::str::from_utf8(&bytes).ok()?)
}

fn parse(text: &str) -> Option<(String, String)> {
    let mut lines = text.strip_prefix(MARK)?.split('\n');
    let (address, root) = (lines.next()?, lines.next()?);
    (!address.is_empty() && !root.is_empty()).then(|| (address.to_string(), root.to_string()))
}

/// Hands the server to the core and returns its name, or None when there is none.
pub fn apply(file: &Path) -> Option<String> {
    let (address, root) = read(file)?;
    let (url, key) = (CString::new(address.as_str()).ok()?, CString::new(root).ok()?);
    // SAFETY: both are valid strings during the call.
    if unsafe { selfremote_core::ffi::selfremote_help_set_server(url.as_ptr(), key.as_ptr()) } == 0 {
        return None;
    }
    Some(address.split("://").last()?.trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_a_filled_block() {
        let root = "a".repeat(64);
        let filled = format!("{:<512}", format!("{MARK}https://help.example.org\n{root}\n"));
        assert_eq!(parse(&filled), Some(("https://help.example.org".into(), root)));
        assert_eq!(parse(&format!("{:<512}", format!("{MARK}\n\n"))), None);
        assert_eq!(parse(&" ".repeat(512)), None);
    }

    #[test]
    fn looks_at_the_end_of_the_file() {
        let path = std::env::temp_dir().join(format!("block-{}", uuid::Uuid::new_v4()));
        let mut bytes = vec![0xFFu8; 3000];
        bytes.extend(format!("{:<512}", format!("{MARK}https://a.example\nff\n")).bytes());
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(read(&path), Some(("https://a.example".into(), "ff".into())));
        std::fs::remove_file(path).unwrap();
    }
}
