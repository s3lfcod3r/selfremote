import AdminLogic
import AppKit
import HelpLogic
import SelfLook

/// Lies over the picture. While drawing is on it takes the mouse, so nothing of it reaches the other computer. The line is
/// shown here at once, the real one follows in the picture.
final class StrokeView: NSView {
    /// The picture of the other side brings the line by then.
    private static let staysFor: TimeInterval = 0.4
    private static let frameTime: TimeInterval = 1.0 / 30

    var place: () -> PicturePlace = { PicturePlace(view: .zero, picture: .zero, screen: .zero) }
    var onSend: ([AssistStroke]) -> Void = { _ in }
    var onPress: () -> Void = {}
    var isActive = false { didSet { if !isActive, oldValue { finish() } } }

    private var pen = StrokePen()
    private var board = StrokeBoard(staysFor: StrokeView.staysFor)
    private var sending: Timer?
    private var fading: Timer?

    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { isActive ? super.hitTest(point) : nil }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { false }

    private static func now() -> TimeInterval { ProcessInfo.processInfo.systemUptime }

    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        StrokeDrawing.draw(board.lines(at: Self.now()), in: place().frame, context)
    }

    private func part(_ event: NSEvent) -> CGPoint? { place().part(convert(event.locationInWindow, from: nil)) }

    private func show(_ point: CGPoint, isDone: Bool = false) {
        board.receive(AssistStroke(id: pen.line, points: [Float(point.x), Float(point.y)], isDone: isDone), at: Self.now())
        needsDisplay = true
    }

    override func mouseDown(with event: NSEvent) {
        onPress()
        guard let point = part(event) else { return }
        finish()
        pen.press(point)
        show(point)
        sending = repeating(StrokePen.pause) { $0.flush() }
    }

    override func mouseDragged(with event: NSEvent) {
        if let point = part(event), pen.move(point) { show(point) }
    }

    override func mouseUp(with event: NSEvent) {
        if let point = part(event), pen.move(point) { show(point) }
        finish()
    }

    // The other buttons mean nothing here, and the picture below must not get them.
    override func rightMouseDown(with event: NSEvent) {}
    override func rightMouseUp(with event: NSEvent) {}
    override func rightMouseDragged(with event: NSEvent) {}
    override func otherMouseDown(with event: NSEvent) {}
    override func otherMouseUp(with event: NSEvent) {}
    override func otherMouseDragged(with event: NSEvent) {}

    private func flush() {
        let strokes = pen.take()
        if !strokes.isEmpty { onSend(strokes) }
    }

    private func finish() {
        sending?.invalidate()
        sending = nil
        guard pen.isDown else { return }
        onSend(pen.release())
        board.receive(AssistStroke(id: pen.line, isDone: true), at: Self.now())
        fading?.invalidate()
        fading = repeating(Self.frameTime) { $0.fade() }
    }

    private func fade() {
        needsDisplay = true
        guard board.lines(at: Self.now()).isEmpty else { return }
        fading?.invalidate()
        fading = nil
    }

    private func repeating(_ pause: TimeInterval, _ work: @escaping @MainActor (StrokeView) -> Void) -> Timer {
        let timer = Timer(timeInterval: pause, repeats: true) { [weak self] timer in
            guard self != nil else { return timer.invalidate() }
            MainActor.assumeIsolated {
                if let self { work(self) }
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        return timer
    }
}
