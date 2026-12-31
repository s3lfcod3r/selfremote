import AppKit
import SwiftUI

/// The one window. It follows the size of its content and stands where the person expects it.
@MainActor
final class HelpWindow {
    static let fullWidth: CGFloat = 432
    static let smallWidth: CGFloat = 212
    private static let edgeGap: CGFloat = 24

    private let model: HelpModel
    private let window: NSWindow
    private var isLive: Bool { model.screen.view == .running }

    init(model: HelpModel) {
        self.model = model
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: Self.fullWidth, height: 560),
                          styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.title = Texts.programName
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isMovableByWindowBackground = true
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.backgroundColor = NSColor(Theme.card)

        let content = WholeView(rootView: HelpContent(model: model) { [weak self] size in self?.fit(size) })
        content.sizingOptions = []
        content.takesFirstClick = { model.screen.view != .asking }
        window.contentView = content
        window.center()
        model.onViewChange = { [weak self] before, now in self?.enter(now, before: before) }
    }

    func open() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(nil)
    }

    /// In front for a question, into the corner during a session.
    private func enter(_ view: HelpView, before: HelpView) {
        let staysInFront = view == .asking || view == .running
        window.level = staysInFront ? .floating : .normal
        window.collectionBehavior = staysInFront ? [.canJoinAllSpaces, .fullScreenAuxiliary] : []
        // During a session the window neither closes nor hides: the person must see that someone is connected.
        let isLive = view == .running
        window.canHide = !isLive
        if isLive { window.styleMask.remove([.closable, .miniaturizable]) } else { window.styleMask.insert([.closable, .miniaturizable]) }
        for button in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
            window.standardWindowButton(button)?.isHidden = isLive
        }
        let area = visibleArea
        if view == .running {
            window.setFrameOrigin(NSPoint(x: area.maxX - window.frame.width - Self.edgeGap, y: area.minY + Self.edgeGap))
        } else if before == .running {
            window.setFrameOrigin(NSPoint(x: area.midX - window.frame.width / 2, y: area.midY - window.frame.height / 2))
        }
        if view == .asking { callAttention() }
    }

    private func callAttention() {
        if window.isMiniaturized { window.deminiaturize(nil) }
        open()
        window.orderFrontRegardless()
        NSApp.requestUserAttention(.criticalRequest)
        NSSound.beep()
    }

    private var visibleArea: NSRect { (window.screen ?? NSScreen.main)?.visibleFrame ?? window.frame }

    /// The corner nearest to the edge of the screen stays where it is, other pages grow around their middle.
    private func fit(_ size: CGSize) {
        guard size.width > 0, size.height > 0, size != window.frame.size else { return }
        let (old, area) = (window.frame, visibleArea)
        var next = NSRect(origin: old.origin, size: size)
        if isLive {
            if old.midX > area.midX { next.origin.x = old.maxX - size.width }
            if old.midY > area.midY { next.origin.y = old.maxY - size.height }
        } else {
            next.origin.x = old.midX - size.width / 2
            next.origin.y = old.midY - size.height / 2
        }
        next.origin.x = max(area.minX, min(next.origin.x, area.maxX - size.width))
        next.origin.y = max(area.minY, min(next.origin.y, area.maxY - size.height))
        window.setFrame(next, display: true)
    }
}

/// The content reaches up to the top edge, the title bar is only there for its buttons.
private final class WholeView<Content: View>: NSHostingView<Content> {
    /// Someone who works in another window ends the session with one click, not with two. The question is the exception:
    /// a click that was meant for something else must not answer it.
    var takesFirstClick: () -> Bool = { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { takesFirstClick() }
    override var safeAreaInsets: NSEdgeInsets { NSEdgeInsets(top: 0, left: 0, bottom: 0, right: 0) }
}
