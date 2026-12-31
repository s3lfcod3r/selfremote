import AppKit
import HelpLogic
import UniformTypeIdentifiers

/// Writes the log to the place the person chooses. This is the only file the program ever writes.
@MainActor
final class LogSaver {
    private var panel: NSSavePanel?

    /// `done` is not called when the person changes their mind.
    func save(_ done: @escaping (_ isSaved: Bool) -> Void) {
        NSApp.activate(ignoringOtherApps: true)
        if let panel { return panel.makeKeyAndOrderFront(nil) }
        let panel = NSSavePanel()
        self.panel = panel
        panel.title = Texts.saveLog
        panel.nameFieldStringValue = LogRecorder.shared.fileName()
        panel.allowedContentTypes = [.plainText]
        panel.canCreateDirectories = true
        panel.begin { [weak self] answer in
            self?.panel = nil
            Self.forgetPlaces()
            guard answer == .OK, let place = panel.url else { return }
            done(Self.write(to: place))
        }
    }

    private static func write(to place: URL) -> Bool {
        let header = LogHeader(version: Texts.version, system: ProcessInfo.processInfo.operatingSystemVersion, isGerman: Texts.isGerman)
        do {
            try LogRecorder.shared.text(header).write(to: place, atomically: true, encoding: .utf8)
            return true
        } catch {
            LogRecorder.shared.note(.problem(.save, code: (error as NSError).code))
            return false
        }
    }

    /// The dialog of the system remembers its last folder. This program leaves no settings behind.
    static func forgetPlaces() {
        if let id = Bundle.main.bundleIdentifier { UserDefaults.standard.removePersistentDomain(forName: id) }
    }
}
