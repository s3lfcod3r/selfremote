//! Names of files, on this computer and on the other one.
use std::cmp::Ordering;

use super::event::Entry;

/// Most file systems take 255 bytes. The rest is for " (2)".
const LONGEST_NAME: usize = 240;

/// "a.txt" becomes "a (2).txt" when the folder already has one: nothing is ever overwritten.
pub fn free_name<'a>(name: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let used: std::collections::HashSet<String> = taken.into_iter().map(str::to_lowercase).collect();
    let (stem, ending) = name.rfind('.').filter(|at| *at > 0).map_or((name, ""), |at| name.split_at(at));
    std::iter::once(name.to_string())
        .chain((2..).map(|count: u64| format!("{stem} ({count}){ending}")))
        .find(|free| !used.contains(&free.to_lowercase()))
        .unwrap_or_default()
}

/// The name comes from the other computer. On this one it must stay a plain name inside the chosen folder.
pub fn local_name(name: &str) -> String {
    let mut short: String = name.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':') { '_' } else { c }).collect();
    while short.len() > LONGEST_NAME {
        short.pop();
    }
    if matches!(short.trim(), "" | "." | "..") { "_".into() } else { short }
}

pub fn join(folder: &str, name: &str, separator: &str) -> String {
    if folder.ends_with(separator) { format!("{folder}{name}") } else { format!("{folder}{separator}{name}") }
}

/// Without the marks Windows puts in front of long paths.
pub fn shown(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    }
}

/// Folders first, and "2" before "10".
pub fn sorted(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural(&a.name, &b.name)));
    entries
}

pub fn natural(a: &str, b: &str) -> Ordering {
    let (left, right) = (pieces(a), pieces(b));
    left.cmp(&right).then_with(|| a.cmp(b))
}

/// Numbers as length and digits, so that they compare by their value; letters without their marks.
fn pieces(text: &str) -> Vec<(bool, usize, String)> {
    let mut all: Vec<(bool, usize, String)> = Vec::new();
    for sign in text.to_lowercase().chars() {
        let is_word = !sign.is_ascii_digit();
        let plain = match sign { 'ä' => 'a', 'ö' => 'o', 'ü' => 'u', other => other };
        match all.last_mut() {
            Some((was_word, _, piece)) if *was_word == is_word => piece.push(plain),
            _ => all.push((is_word, 0, plain.into())),
        }
    }
    for (is_word, length, piece) in all.iter_mut().filter(|(is_word, ..)| !is_word) {
        debug_assert!(!*is_word);
        *piece = piece.trim_start_matches('0').to_string();
        *length = piece.len();
    }
    all
}

/// The person there is being asked right now, or about something else first.
pub fn is_asking(error: &str) -> bool { matches!(error, "awaiting-consent" | "consent-busy") }
pub fn is_refused(error: &str) -> bool { matches!(error, "consent-denied" | "consent-timeout") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_overwrites() {
        assert_eq!(free_name("a.txt", ["A.TXT", "a (2).txt"]), "a (3).txt");
        assert_eq!(free_name(".profile", [".profile"]), ".profile (2)");
        assert_eq!(free_name("new", []), "new");
    }

    #[test]
    fn foreign_names_stay_in_the_folder() {
        for name in ["../../x", "/etc/hosts", "a\\b", "..", "", "a\nb", "a:b", " .. "] {
            let local = local_name(name);
            assert!(!local.contains(['/', '\\', '\n', ':']) && !["", ".", ".."].contains(&local.trim()), "{local}");
        }
        assert!(local_name(&"ü".repeat(400)).len() <= LONGEST_NAME);
    }

    #[test]
    fn paths_of_both_kinds() {
        assert_eq!((join("C:\\", "a", "\\"), join("/home", "a", "/")), ("C:\\a".into(), "/home/a".into()));
        assert_eq!((shown(r"\\?\C:\Daten"), shown(r"\\?\UNC\pc\a")), (r"C:\Daten".into(), r"\\pc\a".into()));
        assert!(is_asking("awaiting-consent") && !is_asking("consent-denied") && is_refused("consent-denied"));
    }

    #[test]
    fn sorts_like_a_person() {
        let entry = |name: &str, is_dir| Entry { name: name.into(), is_dir, ..Default::default() };
        let names: Vec<_> = sorted(vec![entry("Bild 10", false), entry("bild 2", false), entry("Zoo", true), entry("Äpfel", false)]).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Zoo", "Äpfel", "bild 2", "Bild 10"]);
    }
}
