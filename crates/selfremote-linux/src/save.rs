//! Writes the log where the person wants it. Only ever after a click.
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use ashpd::desktop::file_chooser::SelectedFiles;
use ashpd::desktop::ResponseError;

use crate::log::{self, Problem};
use crate::system::Moment;
use crate::texts;

const MOST_NAMES: u32 = 100;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Default)]
pub enum Saving { #[default] Idle, Asking, Saved, /** there is no dialog here */ InDownloads, /** and no folder for downloads */ InHome, Failed }

pub async fn save() -> Saving {
    let name = format!("SelfRemote-Protokoll-{}-{}.txt", log::PROGRAM, Moment::now().for_name());
    keep(texts::save_log(), &name, write).await
}

/// Asks for the place first. Where nobody can be asked it takes the folder for downloads.
pub async fn keep(title: &str, name: &str, write: impl FnOnce(File) -> std::io::Result<()>) -> Saving {
    let (result, done) = match ask(title, name).await {
        Ok(path) => (File::create(path).and_then(write), Saving::Saved),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => return Saving::Idle,
        Err(error) => {
            log::problem(Problem::Save, log::portal_code(&error));
            let done = if downloads().is_some() { Saving::InDownloads } else { Saving::InHome };
            (create_new(&folder(), name).and_then(write), done)
        }
    };
    match result {
        Ok(()) => done,
        Err(error) => {
            log::problem(Problem::Save, error.raw_os_error().unwrap_or(0));
            Saving::Failed
        }
    }
}

async fn ask(title: &str, name: &str) -> Result<PathBuf, ashpd::Error> {
    let request = SelectedFiles::save_file().title(title).current_name(name).modal(true).current_folder(folder())?;
    let picked = request.send().await?.response()?;
    picked.uris().first().and_then(|u| u.to_file_path().ok()).ok_or(ashpd::Error::NoResponse)
}

fn write(mut file: File) -> std::io::Result<()> {
    file.write_all(log::file().as_bytes())?;
    file.sync_all()
}

/// Never replaces a file: nobody was asked about that here.
fn create_new(folder: &Path, name: &str) -> std::io::Result<File> {
    let (stem, kind) = name.rsplit_once('.').unwrap_or((name, "txt"));
    let mut result = Err(std::io::ErrorKind::AlreadyExists.into());
    for i in 1..=MOST_NAMES {
        let name = if i == 1 { name.to_string() } else { format!("{stem}-{i}.{kind}") };
        result = OpenOptions::new().write(true).create_new(true).open(folder.join(name));
        if !matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists) {
            break;
        }
    }
    result
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn folder() -> PathBuf {
    downloads().unwrap_or_else(home)
}

fn downloads() -> Option<PathBuf> {
    let home = home();
    let settings = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from).join("user-dirs.dirs");
    let named = std::fs::read_to_string(settings).ok().and_then(|s| parse_downloads(&s, &home));
    [named, Some(home.join("Downloads"))].into_iter().flatten().find(|p| p.is_dir())
}

/// XDG_DOWNLOAD_DIR="$HOME/Downloads"
fn parse_downloads(settings: &str, home: &Path) -> Option<PathBuf> {
    let value = settings.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?.trim_matches('"');
    match value.strip_prefix("$HOME") {
        Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
        None => value.starts_with('/').then(|| value.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_folder_for_downloads() {
        let home = Path::new("/home/a");
        assert_eq!(parse_downloads("# x\nXDG_DOWNLOAD_DIR=\"$HOME/Laden\"\n", home), Some("/home/a/Laden".into()));
        assert_eq!(parse_downloads("XDG_DOWNLOAD_DIR=\"/data/d\"", home), Some("/data/d".into()));
        assert_eq!(parse_downloads("XDG_MUSIC_DIR=\"$HOME/M\"", home), None);
    }

    #[test]
    fn never_replaces_a_file() {
        let folder = std::env::temp_dir().join(format!("selfremote-save-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir(&folder).unwrap();
        for _ in 0..2 { create_new(&folder, "a.txt").and_then(write).unwrap(); }
        assert!(folder.join("a.txt").is_file() && folder.join("a-2.txt").is_file());
        assert!(create_new(&folder.join("missing"), "a.txt").is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
