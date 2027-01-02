//! What the program says, in German and English. The other languages stand in languages/admin-linux.tsv.

use crate::files::Outcome;
use crate::logic::event::{Place, System};
use crate::logic::keyplan::Special;
use crate::logic::news::Refusal;
use crate::logic::picture::Quality;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[path = "../../../languages/table.rs"]
mod table;
pub use table::language_code;

const LIST: &str = include_str!("../../../languages/admin-linux.tsv");

macro_rules! texts {
    ($($name:ident: $german:literal, $english:literal;)*) => {
        $(pub fn $name() -> &'static str { table::say(LIST, $german, $english) })*
    };
}

texts! {
    program_name: "SelfRemote Admin", "SelfRemote Admin";
    running: "SelfRemote zeigt einen anderen Computer", "SelfRemote is showing another computer";
    cancel: "Abbrechen", "Cancel";
    close: "Schließen", "Close";
    save_log: "Protokoll speichern", "Save log";
    log_saved: "Gespeichert. In der Datei stehen keine Bildschirminhalte, Nummern, Passwörter oder Dateinamen. Du kannst sie weitergeben.",
        "Saved. The file has no screen contents, numbers, passwords or file names. You can pass it on.";
    log_in_downloads: "Die Datei liegt im Ordner für Downloads.", "The file is in your downloads folder.";
    log_in_home: "Die Datei liegt in deinem persönlichen Ordner.", "The file is in your home folder.";
    log_failed: "Das Protokoll konnte nicht gespeichert werden.", "The log could not be saved.";
    log_saved_short: "Protokoll gespeichert", "Log saved";

    no_server_title: "Bitte neu herunterladen", "Please download it again";
    no_server: "Dieses Programm weiß nicht, zu welchem Server es gehört. Lade es noch einmal in der Web-Oberfläche deines Servers herunter.",
        "This program does not know which server it belongs to. Download it again from the web interface of your server.";
    storage_title: "Kein Platz für den Schlüssel", "No place for the key";
    storage: "Das Programm kann in deinem Ordner für Einstellungen (~/.config) nichts speichern. Prüfe den freien Speicher und öffne es noch einmal.",
        "The program cannot save anything in your settings folder (~/.config). Check the free space and open it again.";
    start_failed: "SelfRemote Admin konnte nicht starten.", "SelfRemote Admin could not start.";
    locked_title: "Einmal freischalten", "Unlock it once";
    step_copy: "Kopiere die Gerätekennung.", "Copy the device key.";
    step_unlock: "Öffne in der Web-Oberfläche deines Servers „Geräte“, dann „Admin-Programm freischalten“, und füge sie dort ein.",
        "In the web interface of your server open “Devices”, then “Unlock admin program”, and paste it there.";
    step_file: "Wähle hier die Datei aus, die du dort bekommst.", "Choose the file you get there.";
    device_key: "Gerätekennung", "Device key";
    copy_key: "Gerätekennung kopieren", "Copy device key";
    copied: "Kopiert", "Copied";
    choose_file: "Datei auswählen", "Choose file";
    key_not_a_key: "Das ist keine Schlüsseldatei.", "This is not a key file.";
    key_expired: "Diese Datei ist abgelaufen. Lass dir in der Web-Oberfläche eine neue geben.", "This file has expired. Get a new one in the web interface.";
    key_other_device: "Diese Datei gehört zu einem anderen Gerät. Sie muss für die Gerätekennung oben ausgestellt sein.",
        "This file belongs to another device. It has to be made for the device key above.";
    key_foreign: "Diese Datei kommt nicht von dem Server, zu dem dieses Programm gehört.", "This file does not come from the server this program belongs to.";
    key_not_saved: "Konnte nicht gespeichert werden. Prüfe den freien Speicher.", "Could not be saved. Check the free space.";

    connect_title: "Computer verbinden", "Connect to a computer";
    connect_text: "Gib die Nummer ein, die dir die andere Person vorliest.", "Enter the number the other person reads out to you.";
    number: "Nummer", "Number";
    connect: "Verbinden", "Connect";
    my_computers: "Meine Rechner", "My computers";
    no_computers: "Noch keine. Gespeicherte Rechner stehen hier mit ihrem Namen.", "None yet. Saved computers are listed here by name.";
    add_computer: "Rechner speichern", "Save a computer";
    name: "Name", "Name";
    save: "Speichern", "Save";
    remove: "Entfernen", "Remove";
    online: "Online", "Online";
    offline: "Offline", "Offline";
    book_broken: "Die Liste deiner Rechner lässt sich nicht lesen. Sie bleibt, wie sie ist.", "The list of your computers cannot be read. It stays as it is.";
    book_not_saved: "Die Liste konnte nicht gespeichert werden.", "The list could not be saved.";

    dialing: "Verbindung wird aufgebaut", "Connecting";
    waiting: "Warte auf Erlaubnis", "Waiting for permission";
    waiting_text: "Die andere Person muss jetzt auf „Erlauben“ drücken.", "The other person has to press “Allow” now.";
    try_again: "Noch einmal versuchen", "Try again";
    ended_title: "Sitzung beendet", "Session ended";
    other_ended_text: "Die andere Person hat die Sitzung beendet.", "The other person has ended the session.";
    lost_text: "Die andere Person hat die Sitzung beendet, oder die Verbindung ist abgerissen.", "The other person has ended the session, or the connection was lost.";

    sound: "Ton", "Sound";
    files: "Dateien", "Files";
    terminal: "Befehlszeile", "Command line";
    keys: "Tasten und Bild", "Keys and picture";
    full_screen: "Vollbild", "Full screen";
    disconnect: "Trennen", "Disconnect";
    direct: "Direkt verbunden", "Connected directly";
    relay: "Über deinen Server", "Through your server";
    quiet: "Gerät antwortet gerade nicht, Bild steht", "The device does not answer, the picture stands still";
    waiting_for_picture: "Warte auf das Bild", "Waiting for the picture";
    resuming: "Verbindung unterbrochen, wird wiederhergestellt", "Connection interrupted, reconnecting";
    picture_trouble: "Das Bild lässt sich auf diesem Computer nicht anzeigen.", "The picture cannot be shown on this computer.";
    quality: "Bildqualität", "Picture quality";

    screen: "Bildschirm", "Screen";
    main_screen: "Hauptbildschirm", "main screen";
    draw: "Zeichnen", "Draw";
    drawing_hint: "Zeichne mit der Maus. Sie klickt solange nicht auf dem anderen Computer.", "Draw with the mouse. It does not click on the other computer meanwhile.";
    wipe: "Alles wegwischen", "Wipe everything";
    stop_drawing: "Fertig (Esc)", "Done (Esc)";
    chat: "Chat", "Chat";
    chat_empty: "Hier könnt ihr euch schreiben. Nach der Sitzung ist alles weg.", "You can write to each other here. It is all gone after the session.";
    chat_hint: "Nachricht schreiben", "Write a message";
    chat_send: "Senden", "Send";
    chat_you: "Du", "You";
    chat_other: "Andere Person", "Other person";
    chat_failed: "Nicht gesendet. Versuche es gleich noch einmal.", "Not sent. Try again in a moment.";
    chat_news: "Neue Nachricht im Chat.", "New message in the chat.";
    more: "Mehr", "More";
    info: "PC-Infos", "PC info";
    photo: "Bildschirmfoto", "Screenshot";
    restart: "Neu starten", "Restart";
    elevate: "Admin-Rechte anfragen", "Ask for admin rights";
    is_elevated: "Admin-Rechte sind an", "Admin rights are on";
    restart_sure: "Den anderen Computer wirklich neu starten? Die Person wird vorher gefragt. Nicht Gespeichertes kann verloren gehen.",
        "Really restart the other computer? The person is asked first. Unsaved work can be lost.";
    asked: "Anfrage gesendet.", "Request sent.";
    answer_waiting: "Die Person wird gerade gefragt.", "The person is being asked right now.";
    answer_denied: "Die Person hat abgelehnt.", "The person has declined.";
    answer_busy: "Es ist schon eine andere Frage offen.", "Another question is already open.";
    answer_failed: "Das hat nicht geklappt.", "That did not work.";
    answer_unsupported: "Das kann der andere Computer nicht.", "The other computer cannot do that.";
    elevated: "Du hast jetzt Admin-Rechte.", "You have admin rights now.";
    restarting_title: "Computer startet neu", "The computer is restarting";
    restarting: "Der Computer startet neu. Sobald die Person sich angemeldet hat, wird sie wieder gefragt.",
        "The computer is restarting. As soon as the person has logged in, they are asked again.";
    not_back_title: "Noch nicht zurück", "Not back yet";
    not_back: "Der Computer hat sich nach dem Neustart nicht wieder gemeldet.", "The computer has not come back after the restart.";
    photo_saved: "Bildschirmfoto gespeichert.", "Screenshot saved.";
    photo_in_downloads: "Bildschirmfoto gespeichert, im Ordner für Downloads.", "Screenshot saved in your downloads folder.";
    photo_in_home: "Bildschirmfoto gespeichert, in deinem persönlichen Ordner.", "Screenshot saved in your home folder.";
    wake: "Aufwecken", "Wake up";
    wake_sent: "Weckruf gesendet. Das klappt nur im selben Netz wie der Computer und kann eine Minute dauern.",
        "Wake-up call sent. This only works in the same network as the computer and can take a minute.";
    fact_system: "System", "System";
    fact_name: "Name", "Name";
    fact_processor: "Prozessor", "Processor";
    fact_memory: "Arbeitsspeicher", "Memory";
    fact_running: "Läuft seit", "Running for";

    files_asking: "Dort steht jetzt die Frage, ob du Dateien sehen darfst. Bis zur Antwort reagieren Maus und Tastatur nicht.",
        "The other person is now asked whether you may see files. Mouse and keyboard do not react until they answer.";
    files_denied: "Der Zugriff auf Dateien ist dort nicht erlaubt.", "Access to files is not allowed there.";
    not_shared: "Das andere Gerät gibt diesen Ordner nicht frei.", "The other device does not share this folder.";
    ask_again: "Noch einmal fragen", "Ask again";
    loading: "Wird geladen", "Loading";
    empty_folder: "Dieser Ordner ist leer.", "This folder is empty.";
    back: "Zurück", "Back";
    send_files: "Dateien senden", "Send files";
    send_folder: "Ordner senden", "Send a folder";
    fetch: "Ausgewählte holen", "Fetch selected";
    fetch_to: "Hierher holen", "Fetch to this folder";
    drop_hint: "Du kannst Dateien auch hierher ziehen.", "You can also drag files here.";
    path_hint: "Hier gibt es kein Auswahlfenster. Gib den Ort ein:", "There is no window for choosing here. Enter the place:";
    path_missing: "Dort ist nichts zu finden.", "Nothing can be found there.";
    use_it: "Übernehmen", "Use it";

    terminal_asking: "Dort steht jetzt die Frage, ob du die Befehlszeile benutzen darfst. Bis zur Antwort reagieren Maus und Tastatur nicht.",
        "The other person is now asked whether you may use the command line. Mouse and keyboard do not react until they answer.";
    terminal_denied: "Die Befehlszeile ist dort nicht erlaubt.", "The command line is not allowed there.";
    terminal_ended: "Die Befehlszeile wurde beendet.", "The command line has ended.";
    interrupted: "Die Verbindung war unterbrochen.", "The connection was interrupted.";
    open_again: "Neu öffnen", "Open again";
}

fn pick(german: &'static str, english: &'static str) -> String { table::say(LIST, german, english).into() }
fn fmt(german: &'static str, english: &'static str, values: &[&dyn std::fmt::Display]) -> String { table::fill(table::say(LIST, german, english), values) }
/// Only English writes 12.3, all others 12,3.
fn with_comma(number: String) -> String { if language_code() == "en" { number } else { number.replace('.', ",") } }

pub fn locked(server: &str) -> String {
    fmt("Dieses Programm gehört zu {0} und muss auf diesem Computer einmal freigeschaltet werden.", "This program belongs to {0} and has to be unlocked once on this computer.", &[&server])
}

/// Title and explanation.
pub fn refusal(refusal: Refusal) -> (String, String) {
    match refusal {
        Refusal::Declined => (pick("Abgelehnt", "Declined"), pick("Die andere Person hat die Verbindung nicht erlaubt.",
            "The other person did not allow the connection.")),
        Refusal::NoReply => (pick("Keine Antwort", "No answer"), pick("Die andere Person hat nicht auf die Frage geantwortet.",
            "The other person did not answer the question.")),
        Refusal::Busy => (pick("Gerade besetzt", "Busy"), pick("Dort läuft schon eine Anfrage oder eine Sitzung.",
            "There is already a request or a session.")),
        Refusal::UnknownNumber => (pick("Nummer nicht gefunden", "Number not found"), pick("Unter dieser Nummer ist gerade kein Computer erreichbar. Prüfe sie und ob das Programm dort noch offen ist.",
            "No computer can be reached under this number right now. Check it and whether the program there is still open.")),
        Refusal::TooOften => (pick("Zu viele Versuche", "Too many attempts"), pick("Warte einen Moment und versuche es dann noch einmal.",
            "Wait a moment and then try again.")),
        Refusal::Unreachable => (pick("Nicht erreichbar", "Not reachable"), pick("Der andere Computer antwortet nicht. Prüfe auf beiden Seiten die Internetverbindung.",
            "The other computer does not answer. Check the internet connection on both sides.")),
    }
}

pub fn view_only(system: System) -> String {
    match system {
        System::Android => pick("Du kannst gerade nur zusehen. Auf dem anderen Gerät ist das Bedienen noch nicht eingeschaltet: dort „SelfRemote Hilfe“ öffnen und den Schritten folgen.",
            "You can only watch right now. Control is not switched on yet on the other device: open “SelfRemote Help” there and follow the steps."),
        System::Mac => pick("Du kannst gerade nur zusehen. Die andere Person hat das Steuern nicht erlaubt, oder macOS fragt dort noch danach. Beides lässt sich im Hilfe-Programm ändern.",
            "You can only watch right now. The other person has not allowed control, or macOS there is still asking about it. Both can be changed in the help program."),
        _ => pick("Du kannst gerade nur zusehen. Die andere Person hat das Steuern nicht erlaubt und kann es im Hilfe-Programm einschalten.",
            "You can only watch right now. The other person has not allowed control and can switch it on in the help program."),
    }
}

pub fn fps(count: u32) -> String { fmt("{0} Bilder/s", "{0} fps", &[&count]) }

pub fn quality_name(quality: Quality) -> String {
    match quality {
        Quality::Automatic => pick("Automatisch", "Automatic"),
        Quality::Sharp => pick("Scharf", "Sharp"),
        Quality::Balanced => pick("Ausgewogen", "Balanced"),
        Quality::Saving => pick("Sparsam", "Economical"),
    }
}

pub fn special(key: Special) -> String {
    match key {
        Special::System => pick("Windows-Taste", "Windows key"),
        Special::CloseTab => pick("Strg + W", "Ctrl + W"),
        Special::SwitchWindow => "Alt + Tab".into(),
        Special::CloseWindow => "Alt + F4".into(),
        Special::Tasks => pick("Task-Manager", "Task manager"),
        Special::Secure => pick("Strg + Alt + Entf (nur wenn SelfRemote dort installiert ist)", "Ctrl + Alt + Del (only if SelfRemote is installed there)"),
    }
}

pub fn outcome(outcome: Outcome) -> String {
    match outcome {
        Outcome::Arrived(1) => pick("Angekommen", "Done"),
        Outcome::Arrived(count) => fmt("{0} Einträge sind angekommen", "{0} items have arrived", &[&count]),
        Outcome::Failed { failed, all } => fmt("{0} von {1} wurden nicht übertragen", "{0} of {1} were not transferred", &[&failed, &all]),
    }
}

pub fn place(place: &Place) -> String {
    match place.kind.as_str() {
        "home" => pick("Eigener Ordner", "Home folder"),
        "desktop" => "Desktop".into(),
        "downloads" => "Downloads".into(),
        "documents" => pick("Dokumente", "Documents"),
        "root" => "Computer".into(),
        "drive" => format!("{} {}", pick("Laufwerk", "Drive"), place.label.trim_matches('\\')),
        _ => place.label.clone(),
    }
}

pub fn screen_number(number: usize) -> String { fmt("Bildschirm {0}", "Screen {0}", &[&number]) }
pub fn drive(name: &str) -> String { fmt("Laufwerk {0}", "Drive {0}", &[&name]).trim().into() }

/// Counted as Windows does it, so that 16 GB of memory stay 16 GB.
pub fn free_of(free: u64, total: u64) -> String {
    let one = |bytes: u64| {
        const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
        let (mut value, mut unit) = (bytes as f64, 0);
        while value >= 1023.5 && unit < UNITS.len() - 1 { (value, unit) = (value / 1024.0, unit + 1); }
        let number = if unit < 3 || value >= 99.95 { format!("{value:.0}") } else { format!("{value:.1}").trim_end_matches(".0").to_string() };
        format!("{} {}", with_comma(number), UNITS[unit])
    };
    fmt("{0} frei von {1}", "{0} free of {1}", &[&one(free), &one(total)])
}

pub fn running_time(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        (1, _) => fmt("1 Tag, {0} h", "1 day, {0} h", &[&hours]),
        _ => fmt("{0} Tage, {1} h", "{0} days, {1} h", &[&days, &hours]),
    }
}

/// "12,3 MB"
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes as f64, 0);
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let number = if unit == 0 || value >= 99.95 { format!("{value:.0}") } else { format!("{value:.1}") };
    format!("{} {}", with_comma(number), UNITS[unit])
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_text_is_translated() { super::table::tests::check_list(super::LIST, include_str!("texts.rs")); }
}
