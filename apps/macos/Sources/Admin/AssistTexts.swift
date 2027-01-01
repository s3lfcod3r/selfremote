import AdminLogic
import Foundation
import HelpLogic
import SelfLook

/// Words for chat, drawing, screens, restart, rights and facts.
extension Texts {
    static let screen = pick("Bildschirm", "Screen")
    static let draw = pick("Zeichnen", "Draw")
    static let chat = "Chat"
    static let unread = pick("Ungelesen", "Unread")
    static let more = pick("Mehr", "More")
    static let facts = pick("PC-Infos", "Computer facts")
    static let picture = pick("Bildschirmfoto", "Screenshot")
    static let pictureSaved = pick("Bildschirmfoto gespeichert", "Screenshot saved")
    static let restart = pick("Neu starten", "Restart")
    static let elevate = pick("Admin-Rechte anfragen", "Ask for administrator rights")
    static let isElevated = pick("Admin-Rechte sind an", "Administrator rights are on")
    static let wake = pick("Aufwecken", "Wake up")
    static let wakeSent = pick("Weckruf gesendet. Das klappt nur im selben Netz wie der Computer und kann eine Minute dauern.",
                               "Wake-up call sent. It only works in the same network as the computer and can take a minute.")
    static let didNotWork = pick("Das hat nicht geklappt.", "That did not work.")
    static let drawHint = pick("Ziehe mit der Maus über das Bild. Klicks gehen jetzt nicht an den anderen Computer. Esc beendet das Zeichnen.",
                               "Drag the mouse over the picture. Clicks do not reach the other computer now. Esc ends drawing.")

    static let chatWords = ChatWords(
        own: pick("Du", "You"), other: pick("Die andere Person", "The other person"),
        empty: pick("Hier könnt ihr euch schreiben. Nach der Sitzung ist alles weg.", "Write to each other here. Everything is gone after the session."),
        placeholder: pick("Nachricht", "Message"), send: pick("Senden", "Send"))

    static let restartTitle = pick("Den anderen Computer neu starten?", "Restart the other computer?")
    static let restartText = pick("Die Person wird vorher gefragt. Was dort nicht gespeichert ist, geht verloren.",
                                  "The person is asked first. Whatever is not saved there will be lost.")
    static let restarting = pick("Der Computer startet neu", "The computer is restarting")
    static let restartingText = pick("Sobald die Person sich angemeldet hat, wird sie wieder gefragt.",
                                     "As soon as the person has signed in, they are asked again.")

    static func note(_ note: AskNote) -> String {
        switch note.state {
        case .sent: return pick("Anfrage gesendet.", "Request sent.")
        case .waiting: return pick("Die Person wird gerade gefragt.", "The person is being asked right now.")
        case .denied: return pick("Die Person hat abgelehnt.", "The person has declined.")
        case .busy: return pick("Es ist schon eine andere Frage offen.", "Another question is already open.")
        case .failed: return didNotWork
        case .unsupported: return pick("Das kann der andere Computer nicht.", "The other computer cannot do that.")
        case .noReply: return refusal(.noReply).text
        case .done:
            switch note.what {
            case .restart: return "\(restarting). \(restartingText)"
            case .elevate: return pick("Du hast jetzt Admin-Rechte.", "You have administrator rights now.")
            case .info, .host: return pick("Die Person hat es erlaubt.", "The person has allowed it.")
            }
        }
    }

    static func screen(_ number: Int, _ screen: AssistScreen) -> String {
        let size = screen.width > 0 && screen.height > 0 ? "\(screen.width) × \(screen.height)" : ""
        let more = [screen.isMain ? pick("Hauptbildschirm", "main screen") : "", screen.name, size].filter { !$0.isEmpty }
        let name = pick("Bildschirm \(number)", "Screen \(number)")
        return more.isEmpty ? name : "\(name): \(more.joined(separator: ", "))"
    }

    /// Only what the other computer knows.
    static func rows(_ facts: AssistFacts, _ system: RemoteSystem) -> [(name: String, text: String)] {
        // Every system shows its disks in its own way of counting.
        let disk: ByteCountFormatStyle.Style = system == .mac ? .file : .memory
        func part(_ free: UInt64, _ total: UInt64, _ style: ByteCountFormatStyle.Style) -> String {
            guard Facts.isPlausible(free: free, of: total) else { return "" }
            let (left, all) = (size(free, style), size(total, style))
            return pick("\(left) frei von \(all)", "\(left) free of \(all)")
        }
        var all: [(name: String, text: String)] = [
            (name: "System", text: facts.system),
            (name: "Name", text: facts.computer),
            (name: pick("Prozessor", "Processor"), text: facts.processor),
            (name: pick("Arbeitsspeicher", "Memory"), text: part(facts.memoryFreeBytes, facts.memoryBytes, .memory)),
        ]
        for one in facts.disks {
            all.append((name: pick("Laufwerk \(one.name)", "Disk \(one.name)"), text: part(one.freeBytes, one.totalBytes, disk)))
        }
        if facts.runningS > 0 { all.append((name: pick("Läuft seit", "Running for"), text: time(Facts.running(facts.runningS)))) }
        return all.filter { !$0.text.isEmpty }
    }

    private static func size(_ bytes: UInt64, _ style: ByteCountFormatStyle.Style) -> String {
        Int64(clamping: bytes).formatted(.byteCount(style: style))
    }

    private static func time(_ running: Facts.Running) -> String {
        if running.days > 0 {
            return pick("\(running.days) \(running.days == 1 ? "Tag" : "Tage"), \(running.hours) Std.",
                        "\(running.days) \(running.days == 1 ? "day" : "days"), \(running.hours) h")
        }
        return running.hours > 0 ? pick("\(running.hours) Std. \(running.minutes) Min.", "\(running.hours) h \(running.minutes) min")
            : "\(running.minutes) \(pick("Min.", "min"))"
    }
}
