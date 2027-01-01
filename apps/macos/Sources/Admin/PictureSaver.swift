import AdminLogic
import AppKit
import HelpLogic
import SelfLook
import UniformTypeIdentifiers

/// Writes a picture of the other screen to the place the person chooses.
@MainActor
final class PictureSaver {
    private var panel: NSSavePanel?

    /// `done` is not called when the person changes their mind.
    func save(_ picture: Data, _ done: @escaping (_ isSaved: Bool) -> Void) {
        NSApp.activate(ignoringOtherApps: true)
        if let panel { return panel.makeKeyAndOrderFront(nil) }
        let panel = NSSavePanel()
        self.panel = panel
        panel.title = Texts.picture
        panel.nameFieldStringValue = PictureFile.name()
        panel.allowedContentTypes = [.png]
        panel.canCreateDirectories = true
        panel.begin { [weak self] answer in
            self?.panel = nil
            LogSaver.forgetPlaces()
            guard answer == .OK, let place = panel.url else { return }
            do {
                try picture.write(to: place, options: .atomic)
                done(true)
            } catch {
                LogRecorder.shared.note(.problem(.save, code: (error as NSError).code))
                done(false)
            }
        }
    }

    func close() {
        panel?.cancel(nil)
        panel = nil
    }
}
