import AppKit
import HelpLogic
import SelfLook

/// Shows what the other side draws, over everything except the window of this program. Clicks go through it, and it is part
/// of the recorded picture.
@MainActor
final class DrawingWindow {
    private static let frameTime = 1.0 / 30

    private var board = StrokeBoard()
    private var window: NSWindow?
    private let view = DrawingView()
    private var timer: Timer?

    private static func now() -> TimeInterval { ProcessInfo.processInfo.systemUptime }

    func receive(_ stroke: AssistStroke, on display: CGDirectDisplayID) {
        board.receive(stroke, at: Self.now())
        guard !board.isEmpty else { return clear() }
        guard window == nil else { return }
        guard let screen = NSScreen.screens.first(where: { $0.displayID == display }) else { return clear() }
        open(on: screen)
    }

    func clear() {
        board.clear()
        timer?.invalidate()
        timer = nil
        view.lines = []
        window?.orderOut(nil)
        window = nil
    }

    private func open(on screen: NSScreen) {
        let window = NSWindow(contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.hasShadow = false
        window.ignoresMouseEvents = true
        window.canHide = false
        window.animationBehavior = .none
        // The window of this program floats. A line must never cover the button that ends the session.
        window.level = NSWindow.Level(rawValue: NSWindow.Level.floating.rawValue - 1)
        window.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        window.contentView = view
        window.setFrame(screen.frame, display: true)
        window.orderFrontRegardless()
        self.window = window

        let timer = Timer(timeInterval: Self.frameTime, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.tick() }
        }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
        tick()
    }

    private func tick() {
        let lines = board.lines(at: Self.now())
        guard !lines.isEmpty else { return clear() }
        view.lines = lines
    }
}

private final class DrawingView: NSView {
    var lines: [StrokeBoard.Line] = [] { didSet { if lines != oldValue { needsDisplay = true } } }

    override var isFlipped: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        StrokeDrawing.draw(lines, in: bounds, context)
    }
}

extension NSScreen {
    var displayID: CGDirectDisplayID? { (deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value }

    /// All screens as the other side gets to know them, in pixels.
    static var offered: [AssistScreen] {
        let main = CGMainDisplayID()
        return screens.compactMap { screen in
            guard let id = screen.displayID else { return nil }
            let size = screen.convertRectToBacking(screen.frame).size
            return AssistScreen(id: id, name: screen.localizedName, width: UInt32(max(0, size.width)), height: UInt32(max(0, size.height)),
                                isMain: id == main)
        }
    }
}
