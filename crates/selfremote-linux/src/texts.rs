//! German on German computers, English everywhere else.
use std::sync::OnceLock;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn is_german() -> bool {
    static GERMAN: OnceLock<bool> = OnceLock::new();
    *GERMAN.get_or_init(|| language(|name| std::env::var(name).ok()).to_lowercase().starts_with("de"))
}

/// The same order gettext uses.
fn language(read: impl Fn(&str) -> Option<String>) -> String {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|n| read(n)).find(|v| !v.is_empty()).unwrap_or_default();
    if matches!(locale.as_str(), "" | "C" | "POSIX") {
        return locale;
    }
    read("LANGUAGE").filter(|v| !v.is_empty()).unwrap_or(locale)
}

pub fn language_code() -> &'static str {
    if is_german() { "de" } else { "en" }
}

macro_rules! texts {
    ($($name:ident: $german:literal, $english:literal;)*) => {
        $(pub fn $name() -> &'static str { if is_german() { $german } else { $english } })*
    };
}

texts! {
    program_name: "SelfRemote Hilfe", "SelfRemote Help";
    help_from: "Hilfe über", "Help through";
    no_server_title: "Kein Server eingetragen", "No server entered";
    no_server: "Dieses Programm weiß nicht, zu wem es gehört. Lade es noch einmal von der Seite herunter, die dir die helfende Person genannt hat.",
        "This program does not know who it belongs to. Download it again from the page the person helping you told you about.";
    close: "Schließen", "Close";
    your_number: "Deine Nummer", "Your number";
    trust: "Gib die Nummer nur jemandem, den du kennst und dem du vertraust.", "Only give this number to someone you know and trust.";
    trust_text: "Microsoft, deine Bank oder die Polizei rufen nie an, um auf deinen Computer zu kommen.",
        "Microsoft, your bank or the police never call you to get into your computer.";
    copy_number: "Nummer kopieren", "Copy number";
    copied: "Kopiert", "Copied";
    fetching_number: "Deine Nummer wird geholt …", "Getting your number …";
    ready: "Bereit. Lies die Nummer am Telefon vor. Eine Verbindung gibt es erst, wenn du sie erlaubst. Schließt du das Fenster, ist alles aus.",
        "Ready. Read the number out on the phone. Nobody can connect until you allow it. Closing this window ends everything.";
    ask_title: "Fernhilfe erlauben?", "Allow remote help?";
    ask_text: "Sprichst du gerade mit der Person, die dir helfen soll? Nur dann erlauben.",
        "Are you talking to the person who is meant to help you right now? Only then allow it.";
    control: "Sehen und steuern", "View and control";
    control_text: "Maus und Tastatur sind freigegeben. Für Dateien wirst du extra gefragt.",
        "Mouse and keyboard are shared. You will be asked separately about files.";
    view_only: "Nur zusehen", "View only";
    view_only_text: "Nur der Bildschirm ist zu sehen", "Only the screen can be seen";
    decline: "Ablehnen", "Decline";
    allow: "Erlauben", "Allow";
    running: "Fernhilfe läuft", "Remote help is running";
    interrupted: "Kurz unterbrochen", "Interrupted";
    interrupted_text: "Dieselbe Person kann noch zwei Minuten lang zurückkommen. Mit „Beenden“ verhinderst du das.",
        "The same person can come back for two more minutes. Choose “End” to prevent that.";
    end: "Beenden", "End";
    share_input: "Maus und Tastatur freigeben", "Share mouse and keyboard";
    microphone: "Mein Mikrofon einschalten", "Switch on my microphone";
    microphone_on: "Die andere Person hört dich", "The other person hears you";
    microphone_missing: "Es wurde kein Mikrofon gefunden, oder das System erlaubt es nicht.",
        "There is no microphone, or the system does not allow it.";
    somebody_talks: "Die andere Person spricht mit dir. Schalte dein Mikrofon ein, um zu antworten.",
        "The other person is talking to you. Switch on your microphone to answer.";
    ask_files: "Zugriff auf deine Dateien erlauben?", "Allow access to your files?";
    ask_files_text: "Die andere Person kann dann Dateien ansehen, kopieren, ändern und löschen. Solange du hier nicht antwortest, reagieren ihre Maus und Tastatur nicht.",
        "The other person can then view, copy, change and delete files. Until you answer, their mouse and keyboard do nothing.";
    ask_terminal: "Befehlszeile erlauben?", "Allow the command line?";
    ask_terminal_text: "Damit kann die andere Person Befehle ausführen und alles an diesem Computer ändern. Solange du hier nicht antwortest, reagieren ihre Maus und Tastatur nicht.",
        "With it the other person can run commands and change anything on this computer. Until you answer, their mouse and keyboard do nothing.";
    ask_info: "PC-Infos zeigen?", "Show facts about this computer?";
    ask_info_text: "Darf die andere Seite Angaben zu diesem Computer sehen? System, Speicher und Laufwerke.",
        "May the other side see facts about this computer? System, memory and drives.";
    info_allowed: "Angaben zu diesem Computer sind freigegeben", "Facts about this computer are shared";
    chat: "Chat", "Chat";
    chat_empty: "Hier könnt ihr euch schreiben. Nach der Hilfe ist alles weg.", "You can write to each other here. It is all gone after the session.";
    chat_hint: "Nachricht schreiben", "Write a message";
    chat_send: "Senden", "Send";
    chat_you: "Du", "You";
    chat_other: "Andere Person", "Other person";
    chat_failed: "Nicht gesendet. Versuche es gleich noch einmal.", "Not sent. Try again in a moment.";
    block: "Sperren", "Block";
    files_allowed: "Deine Dateien sind freigegeben", "Your files are shared";
    terminal_allowed: "Die Befehlszeile ist freigegeben", "The command line is shared";
    files_open: "Deine Dateien sind gerade geöffnet", "Your files are open right now";
    terminal_open: "Die Befehlszeile wird gerade benutzt", "The command line is in use right now";
    ended: "Verbindung beendet", "Connection ended";
    declined: "Anfrage abgelehnt", "Request declined";
    ended_text: "Niemand hat mehr Zugriff auf deinen Computer. Die alte Nummer gilt nicht mehr.",
        "Nobody has access to your computer any more. The old number no longer works.";
    free: "SelfRemote ist kostenlos und ohne Werbung.", "SelfRemote is free and has no ads.";
    coffee: "Mit einem Kaffee unterstützen", "Support it with a coffee";
    new_number: "Neue Nummer anzeigen", "Show a new number";
    offline: "Kein Internet", "No internet";
    offline_text: "Prüfe dein WLAN oder Netzwerkkabel. Deine Nummer erscheint, sobald die Verbindung wieder da ist.",
        "Check your Wi-Fi or network cable. Your number appears as soon as the connection is back.";
    refused: "Gerade keine Nummer möglich", "No number available right now";
    refused_text: "Der Dienst antwortet, vergibt aber gerade keine Nummer. Versuche es in ein paar Minuten noch einmal.",
        "The service responds but is not handing out numbers right now. Try again in a few minutes.";
    try_again: "Noch einmal versuchen", "Try again";
    failed_title: "Das hat nicht geklappt", "That did not work";
    start_failed: "SelfRemote Hilfe konnte nicht starten. Lade das Programm neu herunter und öffne es noch einmal.",
        "SelfRemote Help could not start. Download the program again and open it once more.";
    save_log: "Protokoll speichern", "Save log";
    log_saved: "Gespeichert. Du kannst die Datei deinem Helfer schicken. Bildschirminhalte, Passwörter und Dateinamen stehen nicht darin.",
        "Saved. You can send the file to the person helping you. It contains no screen contents, passwords or file names.";
    log_in_downloads: "Die Datei liegt im Ordner für Downloads.", "The file is in your downloads folder.";
    log_in_home: "Die Datei liegt in deinem persönlichen Ordner.", "The file is in your home folder.";
    log_failed: "Das Protokoll konnte nicht gespeichert werden.", "The log could not be saved.";
    crashed: "Ein Fehler ist aufgetreten", "Something went wrong";
    crashed_text: "Die Fernhilfe ist beendet, niemand hat mehr Zugriff auf deinen Computer. Speichere bitte das Protokoll und schicke es deinem Helfer.",
        "Remote help has ended, nobody has access to your computer any more. Please save the log and send it to the person helping you.";
    // Only on Linux
    screen_asking: "Dein Computer fragt dich jetzt, welchen Bildschirm du zeigen willst. Wähle ihn aus und bestätige. Soll die andere Person auch steuern, schalte dort den Fernzugriff ein.",
        "Your computer now asks which screen you want to show. Pick it and confirm. If the other person should also control it, switch on remote interaction there.";
    screen_missing: "Die andere Person sieht nichts, weil der Bildschirm nicht freigegeben ist.",
        "The other person sees nothing because the screen is not shared.";
    screen_again: "Bildschirm zeigen", "Show the screen";
    screen_only: "Dein Computer hat die Steuerung nicht freigegeben, die andere Person kann nur zusehen. Schalte „Maus und Tastatur freigeben“ ein, um es noch einmal zu versuchen.",
        "Your computer did not share its control, the other person can only watch. Switch on “Share mouse and keyboard” to try again.";
}

#[cfg(test)]
mod tests {
    use super::language;

    #[test]
    fn follows_the_order_of_the_system() {
        let with = |pairs: &'static [(&str, &str)]| language(|n| pairs.iter().find(|p| p.0 == n).map(|p| p.1.to_string()));
        assert_eq!(with(&[("LANG", "de_DE.UTF-8")]), "de_DE.UTF-8");
        assert_eq!(with(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:en")]), "de:en");
        assert_eq!(with(&[("LC_ALL", "C"), ("LANGUAGE", "de"), ("LANG", "de_DE")]), "C");
        assert_eq!(with(&[]), "");
    }
}
