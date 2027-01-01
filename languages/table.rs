//! The language of the program, shared by both programs for Linux.
//! Every text is written in German and English in the code. The other languages stand in a list next to
//! this file, found by exactly these two texts. English is used where the system speaks another language.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

const COLUMNS: [&str; 12] = ["en", "de", "fr", "it", "es", "pt", "nl", "pl", "cs", "da", "sv", "fi"];

/// The same order gettext uses. "de:en" are several wishes, the first one that exists here counts.
fn choose(read: impl Fn(&str) -> Option<String>) -> usize {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| read(n)).find(|v| !v.is_empty()).unwrap_or_default();
    if matches!(locale.as_str(), "" | "C" | "POSIX") {
        return 0;
    }
    let wishes = read("LANGUAGE").filter(|v| !v.is_empty()).unwrap_or(locale);
    wishes.split(':').find_map(|wish| {
        let code = wish.split(['_', '.', '@', '-']).next().unwrap_or_default().to_lowercase();
        COLUMNS.iter().position(|c| *c == code)
    }).unwrap_or(0)
}

fn column() -> usize {
    static COLUMN: OnceLock<usize> = OnceLock::new();
    *COLUMN.get_or_init(|| choose(|name| std::env::var(name).ok()))
}

pub fn language_code() -> &'static str { COLUMNS[column()] }

type Rows = HashMap<(String, String), &'static str>;

fn plain(cell: &str) -> String { cell.replace("\\n", "\n").replace("\\\\", "\\") }

fn rows(list: &'static str, column: usize) -> Rows {
    list.lines().skip(1).filter_map(|line| {
        let cells: Vec<&str> = line.split('\t').collect();
        let text: &'static str = Box::leak(plain(cells.get(column)?).into_boxed_str());
        Some(((plain(cells[0]), plain(cells[1])), text))
    }).collect()
}

fn find(list: &'static str, column: usize, german: &'static str, english: &'static str) -> &'static str {
    static ROWS: OnceLock<Rows> = OnceLock::new();
    match column {
        0 => english,
        1 => german,
        _ => ROWS.get_or_init(|| rows(list, column)).get(&(english.to_string(), german.to_string())).copied().unwrap_or(english),
    }
}

/// The text in the language of this computer.
pub fn say(list: &'static str, german: &'static str, english: &'static str) -> &'static str { find(list, column(), german, english) }

/// Puts the values into {0}, {1} … In one go, so that a value with braces stays as it is.
pub fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut done = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        done.push_str(&rest[..at]);
        rest = &rest[at..];
        let hole = rest.find('}').and_then(|end| Some((end, values.get(rest[1..end].parse::<usize>().ok()?)?)));
        match hole {
            Some((end, value)) => { done.push_str(&value.to_string()); rest = &rest[end + 1..]; }
            None => { done.push('{'); rest = &rest[1..]; }
        }
    }
    done + rest
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn follows_the_order_of_the_system() {
        let with = |pairs: &'static [(&str, &str)]| COLUMNS[choose(|n| pairs.iter().find(|p| p.0 == n).map(|p| p.1.to_string()))];
        assert_eq!(with(&[("LANG", "de_DE.UTF-8")]), "de");
        assert_eq!(with(&[("LANG", "pt_BR.UTF-8")]), "pt");
        assert_eq!(with(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:en")]), "de");
        assert_eq!(with(&[("LANG", "tr_TR.UTF-8"), ("LANGUAGE", "tr:fr:en")]), "fr");
        assert_eq!(with(&[("LANG", "tr_TR.UTF-8")]), "en");
        assert_eq!(with(&[("LC_ALL", "C"), ("LANGUAGE", "de"), ("LANG", "de_DE")]), "en");
        assert_eq!(with(&[]), "en");
    }

    #[test]
    fn values_are_put_in_once() {
        assert_eq!(fill("{1} von {0}", &[&"{1}", &2]), "2 von {1}");
        assert_eq!(fill("{a} {7} {", &[&1]), "{a} {7} {");
    }

    /// Every pair of texts in the source has to be in the list, in all languages.
    pub fn check_list(list: &'static str, source: &str) {
        for line in list.lines() {
            assert_eq!(line.split('\t').filter(|c| !c.is_empty()).count(), COLUMNS.len(), "{line}");
        }
        let known = rows(list, 2);
        let mut texts = Vec::new();
        let mut rest = source.split("#[cfg(test)]").next().unwrap();
        while let Some(at) = rest.find('"') {
            let end = at + 1 + rest[at + 1..].find('"').unwrap();
            let between = rest[..at].trim();
            texts.push((between.to_string(), rest[at + 1..end].to_string()));
            rest = &rest[end + 1..];
        }
        let mut pairs = 0;
        for two in texts.windows(2) {
            if two[1].0 != "," || !(two[0].0.ends_with(':') || two[0].0.ends_with("pick(") || two[0].0.ends_with("fmt(")) { continue; }
            pairs += 1;
            let key = (two[1].1.clone(), two[0].1.clone());
            assert!(key.0 == key.1 || known.contains_key(&key), "not translated: {key:?}");
        }
        assert!(pairs > 50, "{pairs}");
    }
}
