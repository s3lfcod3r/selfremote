//! Received files and everything the core wants to store. Nothing of it stays on the computer.
use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PREFIX: &str = "SelfRemote-Hilfe-";
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Creates the folder of this run. Only one help program runs at a time, so older ones are leftovers.
pub fn create() -> std::io::Result<&'static Path> {
    remove_old(&std::env::temp_dir());
    let path = std::env::temp_dir().join(format!("{PREFIX}{}", uuid::Uuid::new_v4().simple()));
    DirBuilder::new().mode(0o700).create(&path)?;
    Ok(FOLDER.get_or_init(|| path))
}

fn remove_old(folder: &Path) {
    // SAFETY: always succeeds.
    let me = unsafe { libc::getuid() };
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX)
            && fs::symlink_metadata(entry.path()).is_ok_and(|m| m.is_dir() && m.uid() == me);
        if is_ours {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn remove() {
    if let Some(path) = FOLDER.get() {
        let _ = fs::remove_dir_all(path);
    }
}
