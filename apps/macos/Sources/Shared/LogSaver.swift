import AppKit
import HelpLogic
import UniformTypeIdentifiers

/// Writes the log to the place the person chooses.
@MainActor
public final class LogSaver {
    private let title: String
    private let program: String
    private let version: String
    private let language: String
    private var panel: NSSavePanel?

    /// `program` is the name in the file, see `LogHeader`.
    public init(title: String, program: String, version: String, language: String) {
        self.title = title
        self.program = program
        self.version = version
        self.language = language
    }

    /// `done` is not called when the person changes their mind.
    public func save(_ done: @escaping (_ isSaved: Bool) -> Void) {
        NSApp.activate(ignoringOtherApps: true)
        if let panel { return panel.makeKeyAndOrderFront(nil) }
        let panel = NSSavePanel()
        self.panel = panel
        panel.title = title
        panel.nameFieldStringValue = LogRecorder.shared.fileName(program: program)
        panel.allowedContentTypes = [.plainText]
        panel.canCreateDirectories = true
        panel.begin { [weak self] answer in
            self?.panel = nil
            Self.forgetPlaces()
            guard answer == .OK, let place = panel.url else { return }
            done(self?.write(to: place) ?? false)
        }
    }

    private func write(to place: URL) -> Bool {
        let header = LogHeader(program: program, version: version, system: ProcessInfo.processInfo.operatingSystemVersion, language: language)
        do {
            try LogRecorder.shared.text(header).write(to: place, atomically: true, encoding: .utf8)
            return true
        } catch {
            LogRecorder.shared.note(.problem(.save, code: (error as NSError).code))
            return false
        }
    }

    /// The dialog of the system remembers its last folder. These programs leave no settings behind.
    public static func forgetPlaces() {
        if let id = Bundle.main.bundleIdentifier { UserDefaults.standard.removePersistentDomain(forName: id) }
    }
}
