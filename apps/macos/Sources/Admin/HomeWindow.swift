import AppKit
import SelfLook
import SwiftUI

/// The first window. It is as high as its content.
@MainActor
final class HomeWindow {
    static let width: CGFloat = 480
    private let window: NSWindow

    init(model: AdminModel) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 600),
                          styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.title = Texts.programName
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isMovableByWindowBackground = true
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.backgroundColor = NSColor(Theme.card)
        window.collectionBehavior = [.fullScreenNone]
        let content = WholeView(rootView: HomeContent(model: model) { [weak self] size in self?.fit(size) })
        content.sizingOptions = []
        window.contentView = content
        window.center()
    }

    func open() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func hide() { window.orderOut(nil) }

    private func fit(_ size: CGSize) {
        guard size.width > 0, size.height > 0, size != window.frame.size else { return }
        let old = window.frame
        let area = (window.screen ?? NSScreen.main)?.visibleFrame ?? old
        var next = NSRect(x: old.midX - size.width / 2, y: old.midY - size.height / 2, width: size.width, height: size.height)
        next.origin.x = max(area.minX, min(next.origin.x, area.maxX - size.width))
        next.origin.y = max(area.minY, min(next.origin.y, area.maxY - size.height))
        window.setFrame(next, display: true)
    }
}
