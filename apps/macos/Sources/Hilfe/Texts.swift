import Foundation
import HelpLogic
import SelfLook

/// What the program says, in German and English. The other languages stand in languages/help-mac.tsv.
enum Texts {
    private static let languages = Languages(bundle: .main)
    static var language: String { languages.code }
    private static func pick(_ german: String, _ english: String, _ values: Any...) -> String { languages.pick(german, english, values) }

    static let programName = pick("SelfRemote Hilfe", "SelfRemote Help")
    static let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    static let about = pick("Über SelfRemote Hilfe", "About SelfRemote Help")
    static let minimize = pick("Im Dock ablegen", "Minimize")
    static let quit = pick("SelfRemote Hilfe beenden", "Quit SelfRemote Help")
    static let close = pick("Schließen", "Close")
    static let edit = pick("Bearbeiten", "Edit")
    static let cut = pick("Ausschneiden", "Cut")
    static let copy = pick("Kopieren", "Copy")
    static let paste = pick("Einsetzen", "Paste")
    static let selectAll = pick("Alles auswählen", "Select all")

    static let helpFrom = pick("Hilfe über", "Help through")
    static let noServerTitle = pick("Bitte neu herunterladen", "Please download it again")
    static let noServer = pick(
        "Dieses Programm weiß nicht, zu wem es gehört. Lade es noch einmal von der Seite herunter, die dir die helfende Person genannt hat.",
        "This program does not know who it belongs to. Download it again from the page the person helping you told you about.")

    static let yourNumber = pick("Deine Nummer", "Your number")
    static let trust = pick(
        "Gib die Nummer nur jemandem, den du kennst und dem du vertraust.",
        "Only give this number to someone you know and trust.")
    static let trustText = pick(
        "Apple, deine Bank oder die Polizei rufen nie an, um auf deinen Computer zu kommen.",
        "Apple, your bank or the police never call you to get into your computer.")
    static let copyNumber = pick("Nummer kopieren", "Copy number")
    static let copied = pick("Kopiert", "Copied")
    static let fetchingNumber = pick("Deine Nummer wird geholt …", "Getting your number …")
    static let ready = pick(
        "Bereit. Lies die Nummer am Telefon vor. Eine Verbindung gibt es erst, wenn du sie erlaubst. Schließt du das Fenster, ist alles aus.",
        "Ready. Read the number out on the phone. Nobody can connect until you allow it. Closing this window ends everything.")

    static let askTitle = pick("Fernhilfe erlauben?", "Allow remote help?")
    static let askText = pick(
        "Sprichst du gerade mit der Person, die dir helfen soll? Nur dann erlauben.",
        "Are you talking to the person who is meant to help you right now? Only then allow it.")
    static let control = pick("Sehen und steuern", "View and control")
    static let controlText = pick("Maus und Tastatur sind freigegeben", "Mouse and keyboard are shared")
    static let viewOnly = pick("Nur zusehen", "View only")
    static let viewOnlyText = pick("Nur der Bildschirm ist zu sehen", "Only the screen can be seen")
    static let decline = pick("Ablehnen", "Decline")
    static let allow = pick("Erlauben", "Allow")

    static let running = pick("Fernhilfe läuft", "Remote help is running")
    static let interrupted = pick("Kurz unterbrochen", "Interrupted")
    static let interruptedText = pick(
        "Dieselbe Person kann noch zwei Minuten lang zurückkommen. Mit „Beenden“ verhinderst du das.",
        "The same person can come back for two more minutes. Choose “End” to prevent that.")
    static let end = pick("Beenden", "End")
    static let fold = pick("Kleiner machen", "Make smaller")
    static let unfold = pick("Größer machen", "Make bigger")
    static let shareInput = pick("Maus und Tastatur freigeben", "Share mouse and keyboard")

    static let askInfo = pick("Darf die andere Seite Angaben zu diesem Computer sehen?", "May the other side see facts about this computer?")
    static let askInfoText = pick("System, Speicher und Laufwerke.", "System, memory and disks.")
    static let chat = "Chat"
    static let unread = pick("Ungelesen", "Unread")
    static let chatWords = ChatWords(
        own: pick("Du", "You"), other: pick("Die andere Person", "The other person"),
        empty: pick("Hier könnt ihr euch schreiben. Nach der Sitzung ist alles weg.", "Write to each other here. Everything is gone after the session."),
        placeholder: pick("Nachricht", "Message"), send: pick("Senden", "Send"))

    static let ended = pick("Verbindung beendet", "Connection ended")
    static let declined = pick("Anfrage abgelehnt", "Request declined")
    static let endedText = pick(
        "Niemand hat mehr Zugriff auf deinen Computer. Die alte Nummer gilt nicht mehr.",
        "Nobody has access to your computer any more. The old number no longer works.")
    static let free = pick("SelfRemote ist kostenlos und ohne Werbung.", "SelfRemote is free and has no ads.")
    static let coffee = pick("Mit einem Kaffee unterstützen", "Support it with a coffee")
    static let newNumber = pick("Neue Nummer anzeigen", "Show a new number")

    static let offline = pick("Kein Internet", "No internet")
    static let offlineText = pick(
        "Prüfe dein WLAN oder Netzwerkkabel. Deine Nummer erscheint, sobald die Verbindung wieder da ist.",
        "Check your Wi-Fi or network cable. Your number appears as soon as the connection is back.")
    static let refused = pick("Gerade keine Nummer möglich", "No number available right now")
    static let refusedText = pick(
        "Der Dienst antwortet, vergibt aber gerade keine Nummer. Versuche es in ein paar Minuten noch einmal.",
        "The service responds but is not handing out numbers right now. Try again in a few minutes.")
    static let tryAgain = pick("Noch einmal versuchen", "Try again")
    static let failedTitle = pick("Start nicht möglich", "Could not start")
    static let failed = pick(
        "SelfRemote Hilfe konnte nicht starten. Lade das Programm neu herunter und öffne es noch einmal.",
        "SelfRemote Help could not start. Download the program again and open it once more.")

    static let saveLog = pick("Protokoll speichern", "Save log")
    static let logSaved = pick(
        "Gespeichert. Du kannst die Datei deinem Helfer schicken. Bildschirminhalte, Passwörter und Dateinamen stehen nicht darin.",
        "Saved. You can send the file to the person helping you. It contains no screen contents, passwords or file names.")
    static let logFailed = pick(
        "Das Speichern hat nicht geklappt. Wähle einen anderen Ort.",
        "The file could not be saved. Choose another place.")

    // Only on the Mac: the permissions of the system.
    static let screenTitle = pick("Bildschirm freigeben", "Share your screen")
    static let screenText = pick(
        "Damit dir jemand helfen kann, muss dein Mac diesem Programm einmal erlauben, den Bildschirm zu zeigen. Gesehen wird trotzdem erst etwas, wenn du eine Anfrage erlaubst.",
        "Before someone can help you, your Mac has to allow this program once to show the screen. Even then nobody sees anything until you allow a request.")
    static let screenSteps = [
        pick("Klicke auf „Einstellungen öffnen“.", "Click “Open settings”."),
        pick("Schalte in der Liste „SelfRemote-Hilfe“ ein. Dein Mac fragt vielleicht nach deinem Passwort.",
             "Switch on “SelfRemote-Hilfe” in the list. Your Mac may ask for your password."),
        pick("Klicke hier auf „Programm neu öffnen“. Danach erscheint deine Nummer.",
             "Click “Reopen program” here. Your number appears after that."),
    ]
    static let screenStuck = pick(
        "Der Schalter ist schon an und es geht trotzdem nicht? Dann gehört er zu einer älteren Datei: Entferne den Eintrag mit „–“ und beginne noch einmal bei 1.",
        "The switch is already on but it does not work? Then it belongs to an older file: remove the entry with “–” and start again at 1.")
    static let openSettings = pick("Einstellungen öffnen", "Open settings")
    static let openAgain = pick("Programm neu öffnen", "Reopen program")
    static let inputMissing = pick(
        "Dein Mac lässt die Steuerung noch nicht zu. Öffne die Einstellungen und schalte bei „Bedienungshilfen“ den Eintrag „SelfRemote-Hilfe“ ein.",
        "Your Mac does not allow control yet. Open the settings and switch on “SelfRemote-Hilfe” under “Accessibility”.")

    static let wholeScreen = pick("Ganzer Bildschirm", "Whole screen")
    static let awakeReason = pick("Fernhilfe läuft", "Remote help is running")
}
