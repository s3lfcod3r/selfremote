//! What the two people write to each other. Only in memory, and gone with the session.

/// The core cuts longer texts.
pub const MOST_LETTERS: usize = 2000;
const MOST_LINES: usize = 300;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line { pub is_own: bool, pub text: String }

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Chat {
    lines: Vec<Line>,
    /// Counts every line there ever was, so that something new is noticed.
    pub count: u64,
}

impl Chat {
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub fn hear(&mut self, text: &str) {
        self.add(false, text);
    }

    pub fn say(&mut self, text: &str) {
        self.add(true, text);
    }

    fn add(&mut self, is_own: bool, text: &str) {
        let text = short(text.trim());
        if text.is_empty() {
            return;
        }
        if self.lines.len() >= MOST_LINES {
            self.lines.remove(0);
        }
        self.lines.push(Line { is_own, text });
        self.count += 1;
    }
}

/// As much of a typed text as can be sent.
pub fn short(text: &str) -> String {
    text.chars().take(MOST_LETTERS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_said_and_counts_what_is_new() {
        let mut chat = Chat::default();
        chat.hear(" Hallo ");
        chat.hear(" \n ");
        chat.say("Guten Tag");
        assert_eq!(chat.count, 2);
        assert_eq!(chat.lines()[0], Line { is_own: false, text: "Hallo".into() });
        assert!(chat.lines()[1].is_own);
    }

    #[test]
    fn nobody_can_fill_the_memory() {
        let mut chat = Chat::default();
        (0..MOST_LINES + 5).for_each(|i| chat.hear(&format!("{i}")));
        assert_eq!((chat.lines().len(), chat.lines()[0].text.as_str()), (MOST_LINES, "5"));
        chat.hear(&"ä".repeat(MOST_LETTERS + 9));
        assert_eq!(chat.lines().last().unwrap().text.chars().count(), MOST_LETTERS);
    }
}
