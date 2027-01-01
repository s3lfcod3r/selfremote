//! Where the key of this device and the list of computers stay: only for this user, every server in a folder of its own.
use std::fs::Permissions;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

const FOLDER: &str = "SelfRemote-Admin";
pub const BOOK: &str = "computers.json";

pub fn folder(server: &str) -> std::io::Result<PathBuf> {
    let settings = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or(std::io::ErrorKind::NotFound)?;
    folder_in(&settings, server)
}

fn folder_in(settings: &Path, server: &str) -> std::io::Result<PathBuf> {
    let name: String = server.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') { c } else { '_' }).collect();
    if name.trim_matches('.').is_empty() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let top = settings.join(FOLDER);
    let folder = top.join(name);
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    // Also when they were there before, with other rights.
    for place in [&top, &folder] {
        std::fs::set_permissions(place, Permissions::from_mode(0o700))?;
    }
    Ok(folder)
}

/// The core leaves the rights of its files to the system. The key in there is only for this user.
pub fn protect(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_file()) {
            let _ = std::fs::set_permissions(entry.path(), Permissions::from_mode(0o600));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_user_gets_in() {
        let settings = std::env::temp_dir().join(format!("selfremote-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(settings.join(FOLDER)).unwrap();
        std::fs::set_permissions(settings.join(FOLDER), Permissions::from_mode(0o755)).unwrap();
        let folder = folder_in(&settings, "help.example.org:8443/../x").unwrap();
        assert_eq!(folder, settings.join(FOLDER).join("help.example.org_8443_.._x"));
        for place in [&folder, &settings.join(FOLDER)] {
            assert_eq!(std::fs::metadata(place).unwrap().permissions().mode() & 0o777, 0o700);
        }
        std::fs::write(folder.join("key"), "x").unwrap();
        std::fs::set_permissions(folder.join("key"), Permissions::from_mode(0o666)).unwrap();
        protect(&folder);
        assert_eq!(std::fs::metadata(folder.join("key")).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(folder_in(&settings, "..").is_err());
        std::fs::remove_dir_all(settings).unwrap();
    }
}
