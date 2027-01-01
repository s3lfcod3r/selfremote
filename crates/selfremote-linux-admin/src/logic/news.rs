//! What the core says about the way to the other computer.
use std::time::Duration;

/// Why there is no session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal { Declined, NoReply, Busy, UnknownNumber, TooOften, Unreachable }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum News {
    Step,
    /// The other person is looking at the question.
    Waiting,
    Connected(String),
    Failed(Refusal),
    Lost,
    /// The other person has ended the session.
    Ended,
}

// The core uses these two sentences for everything that must not say more to someone who guesses numbers.
const UNKNOWN: &str = "设备代码不存在或访问密码错误";
const LIMIT: &str = "尝试次数过多";

impl News {
    pub fn read(status: &str) -> Self {
        if let Some(name) = status.strip_prefix("connected to host:") {
            return Self::Connected(plain_name(name));
        }
        if status.starts_with("connect failed:") {
            return Self::Failed(refusal(status));
        }
        match status {
            "disconnected from host" => Self::Lost,
            "session ended by host" => Self::Ended,
            "awaiting consent" => Self::Waiting,
            _ => Self::Step,
        }
    }
}

fn refusal(status: &str) -> Refusal {
    const WORDS: [(&str, Refusal); 5] = [
        ("consent-denied", Refusal::Declined), ("consent-timeout", Refusal::NoReply), ("consent-busy", Refusal::Busy),
        (LIMIT, Refusal::TooOften), (UNKNOWN, Refusal::UnknownNumber),
    ];
    WORDS.iter().find(|(word, _)| status.contains(word)).map_or(Refusal::Unreachable, |(_, refusal)| *refusal)
}

/// The core adds the way in Chinese in brackets.
fn plain_name(text: &str) -> String {
    let name = text.trim();
    let is_way = |inside: &str| inside.ends_with(')') && inside.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    match name.rsplit_once(" (") {
        Some((before, inside)) if is_way(inside) => before.to_string(),
        _ => name.to_string(),
    }
}

/// After a gap the other computer lets the same device back in for two minutes without a new question.
const LONGEST: Duration = Duration::from_secs(120);
const PAUSES: [Duration; 4] = [Duration::from_millis(500), Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];

pub fn pause_before(attempt: usize) -> Duration {
    PAUSES[attempt.min(PAUSES.len() - 1)]
}

/// Someone who refuses or has ended the session is not asked again and again.
pub fn goes_on(refusal: Refusal, lost_for: Duration) -> bool {
    !matches!(refusal, Refusal::Declined | Refusal::NoReply | Refusal::Busy) && lost_for < LONGEST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_the_core() {
        let failed = |text: &str| News::read(&format!("connect failed: {text}"));
        assert_eq!(News::read("awaiting consent"), News::Waiting);
        assert_eq!(News::read("connected to host: Büro-PC (局域网直连)"), News::Connected("Büro-PC".into()));
        assert_eq!(News::read("connected to host: PC (alt)"), News::Connected("PC (alt)".into()));
        assert_eq!(failed("pairing rejected: consent-denied"), News::Failed(Refusal::Declined));
        assert_eq!(failed("consent-timeout"), News::Failed(Refusal::NoReply));
        assert_eq!(failed("consent-busy"), News::Failed(Refusal::Busy));
        assert_eq!(failed(UNKNOWN), News::Failed(Refusal::UnknownNumber));
        assert_eq!(failed(LIMIT), News::Failed(Refusal::TooOften));
        assert_eq!(failed("something"), News::Failed(Refusal::Unreachable));
        assert_eq!(News::read("disconnected from host"), News::Lost);
        assert_eq!(News::read("session ended by host"), News::Ended);
        assert_eq!(News::read("resolving"), News::Step);
    }

    #[test]
    fn comes_back_only_when_it_is_welcome() {
        assert_eq!([0, 1, 2, 3, 9].map(|n| pause_before(n).as_millis()), [500, 1000, 2000, 4000, 4000]);
        assert!(goes_on(Refusal::Unreachable, Duration::from_secs(100)));
        assert!(!goes_on(Refusal::Unreachable, Duration::from_secs(120)));
        assert!(!goes_on(Refusal::Declined, Duration::from_secs(1)));
    }
}
