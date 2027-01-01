import AdminLogic
import Foundation
import HelpLogic

/// What the program says, in German and English. The other languages stand in languages/admin-mac.tsv.
enum Texts {
    private static let languages = Languages(bundle: .main)
    static var language: String { languages.code }
    static func pick(_ german: String, _ english: String, _ values: Any...) -> String { languages.pick(german, english, values) }

    static let programName = "SelfRemote Admin"
    static let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    static let about = pick("Über SelfRemote Admin", "About SelfRemote Admin")
    static let hide = pick("SelfRemote Admin ausblenden", "Hide SelfRemote Admin")
    static let minimize = pick("Im Dock ablegen", "Minimize")
    static let fullScreen = pick("Vollbild", "Full screen")
    static let quit = pick("SelfRemote Admin beenden", "Quit SelfRemote Admin")
    static let edit = pick("Bearbeiten", "Edit")
    static let cut = pick("Ausschneiden", "Cut")
    static let copy = pick("Kopieren", "Copy")
    static let paste = pick("Einsetzen", "Paste")
    static let selectAll = pick("Alles auswählen", "Select all")
    static let cancel = pick("Abbrechen", "Cancel")
    static let close = pick("Schließen", "Close")
    static let saveLog = pick("Protokoll speichern", "Save log")
    static let logSaved = pick(
        "Gespeichert. In der Datei stehen keine Bildschirminhalte, Nummern, Passwörter oder Dateinamen. Du kannst sie weitergeben.",
        "Saved. The file has no screen contents, numbers, passwords or file names. You can pass it on.")
    static let logFailed = pick("Das Protokoll konnte dort nicht gespeichert werden. Wähle einen anderen Ordner.",
                                "The log could not be saved there. Choose another folder.")
    static let awakeReason = pick("SelfRemote zeigt einen anderen Computer", "SelfRemote is showing another computer")

    // Before the first use
    static let noServerTitle = pick("Bitte neu herunterladen", "Please download it again")
    static let noServer = pick(
        "Dieses Programm weiß nicht, zu welchem Server es gehört. Lade es noch einmal in der Web-Oberfläche deines Servers herunter.",
        "This program does not know which server it belongs to. Download it again from the web interface of your server.")
    static let storageTitle = pick("Kein Platz für den Schlüssel", "No place for the key")
    static let storage = pick(
        "Das Programm kann in deinem Ordner „Library/Application Support“ nichts speichern. Prüfe den freien Speicher und öffne es noch einmal.",
        "The program cannot save anything in your folder “Library/Application Support”. Check the free space and open it again.")
    static let lockedTitle = pick("Einmal freischalten", "Unlock it once")
    static func locked(_ server: String) -> String {
        pick("Dieses Programm gehört zu {0} und muss auf diesem Mac einmal freigeschaltet werden.",
             "This program belongs to {0} and has to be unlocked once on this Mac.", server)
    }
    static let lockedSteps = [
        pick("Kopiere die Gerätekennung.",
             "Copy the device key."),
        pick("Öffne in der Web-Oberfläche deines Servers „Geräte“, dann „Admin-Programm freischalten“, und füge sie dort ein.",
             "In the web interface of your server open “Devices”, then “Unlock admin program”, and paste it there."),
        pick("Wähle hier die Datei aus, die du dort bekommst.",
             "Choose the file you get there.")]
    static let deviceKey = pick("Gerätekennung", "Device key")
    static let copyKey = pick("Gerätekennung kopieren", "Copy device key")
    static let copied = pick("Kopiert", "Copied")
    static let chooseFile = pick("Datei auswählen", "Choose file")
    static let keyNotAKey = pick("Das ist keine Schlüsseldatei.", "This is not a key file.")
    static let keyExpired = pick("Diese Datei ist abgelaufen. Lass dir in der Web-Oberfläche eine neue geben.",
                                 "This file has expired. Get a new one in the web interface.")
    static let keyOtherDevice = pick("Diese Datei gehört zu einem anderen Gerät. Sie muss für die Gerätekennung oben ausgestellt sein.",
                                     "This file belongs to another device. It has to be made for the device key above.")
    static let keyForeign = pick("Diese Datei kommt nicht von dem Server, zu dem dieses Programm gehört.",
                                 "This file does not come from the server this program belongs to.")
    static let keyNotSaved = pick("Konnte nicht gespeichert werden. Prüfe den freien Speicher.", "Could not be saved. Check the free space.")

    // Home
    static let connectTitle = pick("Computer verbinden", "Connect to a computer")
    static let connectText = pick("Gib die Nummer ein, die dir die andere Person vorliest.", "Enter the number the other person reads out to you.")
    static let number = pick("Nummer", "Number")
    static let connect = pick("Verbinden", "Connect")
    static let myComputers = pick("Meine Rechner", "My computers")
    static let noComputers = pick("Noch keine. Gespeicherte Rechner stehen hier mit ihrem Namen.",
                                  "None yet. Saved computers are listed here by name.")
    static let addComputer = pick("Rechner speichern", "Save a computer")
    static let name = pick("Name", "Name")
    static let save = pick("Speichern", "Save")
    static let remove = pick("Entfernen", "Remove")
    static let online = pick("Online", "Online")
    static let offline = pick("Offline", "Offline")
    static let bookBroken = pick("Die Liste deiner Rechner lässt sich nicht lesen. Sie bleibt, wie sie ist.",
                                 "The list of your computers cannot be read. It stays as it is.")
    static let bookNotSaved = pick("Die Liste konnte nicht gespeichert werden.", "The list could not be saved.")

    // On the way
    static let dialing = pick("Verbindung wird aufgebaut", "Connecting")
    static let waiting = pick("Warte auf Erlaubnis", "Waiting for permission")
    static let waitingText = pick("Die andere Person muss jetzt auf „Erlauben“ drücken.", "The other person has to press “Allow” now.")
    static func refusal(_ refusal: Refusal) -> (title: String, text: String) {
        switch refusal {
        case .declined: return (pick("Abgelehnt", "Declined"), pick("Die andere Person hat die Verbindung nicht erlaubt.",
                                                                    "The other person did not allow the connection."))
        case .noReply: return (pick("Keine Antwort", "No answer"), pick("Die andere Person hat nicht auf die Frage geantwortet.",
                                                                       "The other person did not answer the question."))
        case .busy: return (pick("Gerade besetzt", "Busy"), pick("Dort läuft schon eine Anfrage oder eine Sitzung.",
                                                                "There is already a request or a session."))
        case .unknownNumber: return (pick("Nummer nicht gefunden", "Number not found"),
                                     pick("Unter dieser Nummer ist gerade kein Computer erreichbar. Prüfe sie und ob das Programm dort noch offen ist.",
                                          "No computer can be reached under this number right now. Check it and whether the program there is still open."))
        case .tooOften: return (pick("Zu viele Versuche", "Too many attempts"), pick("Warte einen Moment und versuche es dann noch einmal.",
                                                                                   "Wait a moment and then try again."))
        case .unreachable: return (pick("Nicht erreichbar", "Not reachable"),
                                   pick("Der andere Computer antwortet nicht. Prüfe auf beiden Seiten die Internetverbindung.",
                                        "The other computer does not answer. Check the internet connection on both sides."))
        }
    }
    static let tryAgain = pick("Noch einmal versuchen", "Try again")
    static let endedTitle = pick("Sitzung beendet", "Session ended")
    static let otherEndedText = pick("Die andere Person hat die Sitzung beendet.", "The other person has ended the session.")
    static let lostText = pick("Die andere Person hat die Sitzung beendet, oder die Verbindung ist abgerissen.",
                               "The other person has ended the session, or the connection was lost.")

    // Session
    static let sound = pick("Ton", "Sound")
    static let files = pick("Dateien", "Files")
    static let terminal = pick("Befehlszeile", "Command line")
    static let keys = pick("Tasten und Bild", "Keys and picture")
    static let disconnect = pick("Trennen", "Disconnect")
    static let direct = pick("Direkt verbunden", "Connected directly")
    static let relay = pick("Über deinen Server", "Through your server")
    static let quiet = pick("Gerät antwortet gerade nicht, Bild steht", "The device does not answer, the picture stands still")
    static let waitingForPicture = pick("Warte auf das Bild", "Waiting for the picture")
    static let resuming = pick("Verbindung unterbrochen, wird wiederhergestellt", "Connection interrupted, reconnecting")
    static func fps(_ count: Int) -> String { pick("{0} Bilder/s", "{0} fps", count) }
    static func viewOnly(_ system: RemoteSystem) -> String {
        if system == .android {
            return pick("Du kannst gerade nur zusehen. Auf dem anderen Gerät ist das Bedienen noch nicht eingeschaltet: dort „SelfRemote Hilfe“ öffnen und den Schritten folgen.",
                        "You can only watch right now. Control is not switched on yet on the other device: open “SelfRemote Help” there and follow the steps.")
        }
        return system == .mac
            ? pick("Du kannst gerade nur zusehen. Die andere Person hat das Steuern nicht erlaubt, oder macOS fragt dort noch danach. Beides lässt sich im Hilfe-Programm ändern.",
                   "You can only watch right now. The other person has not allowed control, or macOS there is still asking about it. Both can be changed in the help program.")
            : pick("Du kannst gerade nur zusehen. Die andere Person hat das Steuern nicht erlaubt und kann es im Hilfe-Programm einschalten.",
                   "You can only watch right now. The other person has not allowed control and can switch it on in the help program.")
    }
    static let logSavedShort = pick("Protokoll gespeichert", "Log saved")
    static func screen(of name: String) -> String { pick("Bildschirm von {0}", "Screen of {0}", name) }
    static let quality = pick("Bildqualität", "Picture quality")
    static func quality(_ quality: PictureQuality) -> String {
        switch quality {
        case .automatic: return pick("Automatisch", "Automatic")
        case .sharp: return pick("Scharf", "Sharp")
        case .balanced: return pick("Ausgewogen", "Balanced")
        case .saving: return pick("Sparsam", "Economical")
        }
    }
    static func special(_ key: KeyPlan.Special) -> String {
        switch key {
        case .system: return pick("Windows-Taste", "Windows key")
        case .closeTab: return pick("Strg + W", "Ctrl + W")
        case .switchWindow: return "Alt + Tab"
        case .closeWindow: return "Alt + F4"
        case .tasks: return pick("Task-Manager", "Task manager")
        case .secure: return pick("Strg + Alt + Entf (nur wenn SelfRemote dort installiert ist)",
                                  "Ctrl + Alt + Del (only if SelfRemote is installed there)")
        }
    }

    // Files
    static let filesAsking = pick("Dort steht jetzt die Frage, ob du Dateien sehen darfst. Bis zur Antwort reagieren Maus und Tastatur nicht.",
                                  "The other person is now asked whether you may see files. Mouse and keyboard do not react until they answer.")
    static let filesDenied = pick("Der Zugriff auf Dateien ist dort nicht erlaubt.", "Access to files is not allowed there.")
    static let notShared = pick("Das andere Gerät gibt diesen Ordner nicht frei.", "The other device does not share this folder.")
    static let askAgain = pick("Noch einmal fragen", "Ask again")
    static let loading = pick("Wird geladen", "Loading")
    static let emptyFolder = pick("Dieser Ordner ist leer.", "This folder is empty.")
    static let back = pick("Zurück", "Back")
    static let openFolder = pick("Öffnen", "Open")
    static let send = pick("Senden", "Send")
    static let fetch = pick("Holen", "Fetch")
    static let sendHint = pick("Öffne zuerst den Ordner, in den die Datei soll.", "First open the folder the file should go to.")
    static let dropHint = pick("Du kannst Dateien auch aus dem Finder hierher ziehen.", "You can also drag files here from the Finder.")
    static let fetchTo = pick("Hierher holen", "Fetch to this folder")
    static func arrived(_ count: Int) -> String { count == 1 ? pick("Angekommen", "Done") : pick("{0} Einträge sind angekommen", "{0} items have arrived", count) }
    static func failed(_ failed: Int, of all: Int) -> String {
        pick("{0} von {1} wurden nicht übertragen", "{0} of {1} were not transferred", failed, all)
    }
    static func place(_ place: RemotePlace) -> String {
        switch place.kind {
        case "home": return pick("Eigener Ordner", "Home folder")
        case "desktop": return "Desktop"
        case "downloads": return pick("Downloads", "Downloads")
        case "documents": return pick("Dokumente", "Documents")
        case "root": return "Computer"
        case "drive": return pick("Laufwerk ", "Drive ") + place.label.trimmingCharacters(in: CharacterSet(charactersIn: "\\"))
        default: return place.label
        }
    }

    // Command line
    static let terminalAsking = pick(
        "Dort steht jetzt die Frage, ob du die Befehlszeile benutzen darfst. Bis zur Antwort reagieren Maus und Tastatur nicht.",
        "The other person is now asked whether you may use the command line. Mouse and keyboard do not react until they answer.")
    static let terminalDenied = pick("Die Befehlszeile ist dort nicht erlaubt.", "The command line is not allowed there.")
    static let terminalEnded = pick("Die Befehlszeile wurde beendet.", "The command line has ended.")
    static let terminalLost = pick("Die Verbindung war unterbrochen.", "The connection was interrupted.")
    static let openAgain = pick("Neu öffnen", "Open again")
}
