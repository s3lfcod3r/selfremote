import AppKit
import SelfLook
import SwiftUI

/// The window of a running session.
@MainActor
final class SessionWindow: NSObject, NSWindowDelegate {
    private static let size = NSSize(width: 1200, height: 780)
    private static let least = NSSize(width: 760, height: 480)
    let window: NSWindow
    private let session: AdminSession
    private let logSaver: LogSaver
    private let pictureSaver = PictureSaver()

    init(session: AdminSession, logSaver: LogSaver) {
        self.session = session
        self.logSaver = logSaver
        window = NSWindow(contentRect: NSRect(origin: .zero, size: Self.size),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        super.init()
        window.title = session.name.isEmpty ? Texts.programName : session.name
        window.minSize = Self.least
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.collectionBehavior = [.fullScreenPrimary]
        window.backgroundColor = NSColor(Theme.card)
        window.delegate = self
        let content = NSHostingView(rootView: SessionContent(
            session: session, files: session.files, terminal: session.terminal, assist: session.assist,
            onFullScreen: { [weak self] in self?.window.toggleFullScreen(nil) },
            onSaveLog: { [weak self] done in self?.logSaver.save(done) },
            onPicture: { [weak self] done in self?.savePicture(done) }))
        content.sizingOptions = []
        window.contentView = content
        window.setContentSize(Self.size)
        window.center()
    }

    func open() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func close() {
        window.delegate = nil
        pictureSaver.close()
        window.close()
    }

    private func savePicture(_ done: @escaping (Bool) -> Void) {
        session.player.takeStill { [weak self] picture in
            DispatchQueue.main.async { [weak self] in
                guard let self, self.window.isVisible else { return }
                guard let picture else { return done(false) }
                self.pictureSaver.save(picture, done)
            }
        }
    }

    /// Closing the window ends the session; that closes the window.
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        session.end()
        return false
    }
}
