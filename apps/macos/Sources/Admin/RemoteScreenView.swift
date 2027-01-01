import AdminLogic
import AppKit
import SelfLook
import SwiftUI

struct RemoteScreen: NSViewRepresentable {
    @ObservedObject var session: AdminSession
    /// Only watched, so that the view follows when drawing begins or ends.
    @ObservedObject var assist: AssistModel

    func makeNSView(context: Context) -> RemoteScreenView { RemoteScreenView(session: session) }
    func updateNSView(_ view: RemoteScreenView, context: Context) { view.refresh() }
}

/// Shows the other screen and passes on what mouse and keyboard do in it.
final class RemoteScreenView: NSView, NSTextInputClient {
    private static let movePause = 0.012
    private static let escape: UInt16 = 53
    private static let cursors: [String: NSCursor] = [
        "ibeam": .iBeam, "pointing_hand": .pointingHand, "resize_lr": .resizeLeftRight, "resize_ud": .resizeUpDown,
        "open_hand": .openHand, "closed_hand": .closedHand, "crosshair": .crosshair,
    ]
    /// Shortcuts that this Mac keeps: quit, hide.
    private static let own: Set<String> = ["q", "h"]

    private let session: AdminSession
    private let strokes = StrokeView()
    private var marked = ""
    /// What was sent for a key that is held, so that exactly that is released again.
    private var pressed: [UInt16: KeyPlan.Stroke] = [:]
    private var buttons: Set<UInt32> = []
    private var nextMove: (kind: AdminCore.MouseKind, point: CGPoint, button: UInt32, held: KeyPlan.Modifiers)?
    private var isMoveWaiting = false
    private var shownCursor = ""

    init(session: AdminSession) {
        self.session = session
        super.init(frame: .zero)
        wantsLayer = true
        layer?.backgroundColor = CGColor(gray: 0, alpha: 1)
        layer?.addSublayer(session.player.layer)
        strokes.place = { [weak self] in self?.place ?? PicturePlace(view: .zero, picture: .zero, screen: .zero) }
        strokes.onSend = { [weak session] in session?.assist.send($0) }
        strokes.onPress = { [weak self] in
            guard let self else { return }
            self.window?.makeFirstResponder(self)
        }
        addSubview(strokes)
        // The picture is a layer without a view.
        strokes.wantsLayer = true
        strokes.layer?.zPosition = 1
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(Texts.screen(of: session.name))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("not used") }

    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { false }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self, name: NSWindow.didResignKeyNotification, object: nil)
        guard let window else { return }
        window.makeFirstResponder(self)
        NotificationCenter.default.addObserver(self, selector: #selector(letGo), name: NSWindow.didResignKeyNotification, object: window)
    }

    func refresh() {
        needsLayout = true
        if strokes.isActive != isDrawing {
            strokes.isActive = isDrawing
            letGo()
            // Esc has to arrive here.
            if isDrawing { window?.makeFirstResponder(self) }
            window?.invalidateCursorRects(for: self)
        }
        if session.cursor != shownCursor {
            shownCursor = session.cursor
            window?.invalidateCursorRects(for: self)
        }
    }

    private var isDrawing: Bool { session.assist.isDrawing }
    private var place: PicturePlace { session.place(in: bounds.size) }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        // In the middle, so it does not matter from which side is counted.
        session.player.layer.frame = place.frame
        strokes.frame = bounds
        CATransaction.commit()
    }

    override func resetCursorRects() { addCursorRect(place.frame, cursor: isDrawing ? .crosshair : Self.cursors[session.cursor] ?? .arrow) }

    // MARK: - Mouse

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .activeInKeyWindow, .inVisibleRect], owner: self, userInfo: nil))
    }

    private func remote(_ event: NSEvent) -> CGPoint? {
        let point = convert(event.locationInWindow, from: nil)
        return place.remote(CGPoint(x: point.x, y: bounds.height - point.y))
    }

    /// No more moves than a screen can show; the last one always arrives.
    private func move(_ kind: AdminCore.MouseKind, _ event: NSEvent, button: UInt32 = 0) {
        guard let point = remote(event) else { return }
        nextMove = (kind, point, button, KeyPlan.Modifiers(event.modifierFlags))
        guard !isMoveWaiting else { return }
        flushMove()
        isMoveWaiting = true
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.movePause) { [weak self] in
            MainActor.assumeIsolated {
                self?.isMoveWaiting = false
                self?.flushMove()
            }
        }
    }

    private func flushMove() {
        guard let move = nextMove else { return }
        nextMove = nil
        session.mouse(move.kind, at: move.point, button: move.button, clicks: 1, held: move.held)
    }

    private func press(_ event: NSEvent, _ button: UInt32) {
        window?.makeFirstResponder(self)
        guard let point = remote(event) else { return }
        flushMove()
        buttons.insert(button)
        session.mouse(.down, at: point, button: button, clicks: event.clickCount, held: KeyPlan.Modifiers(event.modifierFlags))
    }

    private func release(_ event: NSEvent, _ button: UInt32) {
        guard buttons.remove(button) != nil, let point = remote(event) else { return }
        flushMove()
        session.mouse(.up, at: point, button: button, clicks: event.clickCount, held: KeyPlan.Modifiers(event.modifierFlags))
    }

    override func mouseMoved(with event: NSEvent) { if !isDrawing { move(.move, event) } }
    override func mouseDown(with event: NSEvent) { press(event, 0) }
    override func mouseUp(with event: NSEvent) { release(event, 0) }
    override func mouseDragged(with event: NSEvent) { move(.drag, event) }
    override func rightMouseDown(with event: NSEvent) { press(event, 1) }
    override func rightMouseUp(with event: NSEvent) { release(event, 1) }
    override func rightMouseDragged(with event: NSEvent) { move(.drag, event, button: 1) }
    override func otherMouseDown(with event: NSEvent) { if event.buttonNumber == 2 { press(event, 2) } }
    override func otherMouseUp(with event: NSEvent) { if event.buttonNumber == 2 { release(event, 2) } }
    override func otherMouseDragged(with event: NSEvent) { if event.buttonNumber == 2 { move(.drag, event, button: 2) } }

    override func scrollWheel(with event: NSEvent) {
        guard let point = remote(event) else { return }
        flushMove()
        session.scroll(at: point, dx: event.scrollingDeltaX, dy: event.scrollingDeltaY, isPrecise: event.hasPreciseScrollingDeltas,
                       held: KeyPlan.Modifiers(event.modifierFlags))
    }

    // MARK: - Keyboard

    /// Shortcuts belong to the other computer while its screen has the keyboard, before the menu of this one sees them.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, window?.firstResponder === self else { return false }
        let held = KeyPlan.Modifiers(event.modifierFlags)
        let letter = event.charactersIgnoringModifiers?.lowercased() ?? ""
        guard held.contains(.command), !Self.own.contains(letter), !(letter == "f" && held.contains(.control)) else { return false }
        keyDown(with: event)
        return true
    }

    override func keyDown(with event: NSEvent) {
        if isDrawing, event.keyCode == Self.escape { return session.assist.setDrawing(false) }
        let held = KeyPlan.Modifiers(event.modifierFlags)
        let action = KeyPlan.action(key: event.keyCode, letter: event.charactersIgnoringModifiers ?? "", held: held, system: session.system)
        // While an accent waits for its letter, every key belongs to the input system.
        guard marked.isEmpty || held.contains(.command) else { return interpretKeyEvents([event]) }
        switch action {
        case .text: interpretKeyEvents([event])
        case .stroke(let stroke): press(stroke, event)
        case .paste(let stroke):
            if !event.isARepeat { session.offerClipboard() }
            press(stroke, event)
        }
    }

    private func press(_ stroke: KeyPlan.Stroke, _ event: NSEvent) {
        pressed[event.keyCode] = stroke
        session.key(stroke, isDown: true, isRepeat: event.isARepeat)
    }

    override func keyUp(with event: NSEvent) {
        if let stroke = pressed.removeValue(forKey: event.keyCode) { session.key(stroke, isDown: false, isRepeat: false) }
    }

    override func flagsChanged(with event: NSEvent) {
        // macOS does not report the release of a key while Command is held.
        if !event.modifierFlags.contains(.command) { releaseKeys() }
    }

    private func releaseKeys() {
        let held = pressed
        pressed.removeAll()
        held.values.forEach { session.key($0, isDown: false, isRepeat: false) }
    }

    /// Nothing may stay pressed over there when this window loses the keyboard.
    @objc private func letGo() {
        releaseKeys()
        guard !buttons.isEmpty, let window else { return }
        let point = convert(window.mouseLocationOutsideOfEventStream, from: nil)
        if let remote = place.remote(CGPoint(x: point.x, y: bounds.height - point.y)) {
            buttons.forEach { session.mouse(.up, at: remote, button: $0, clicks: 1, held: []) }
        }
        buttons.removeAll()
    }

    override func resignFirstResponder() -> Bool {
        letGo()
        marked = ""
        inputContext?.discardMarkedText()
        return true
    }

    // MARK: - Text, with dead keys

    func insertText(_ string: Any, replacementRange: NSRange) {
        marked = ""
        session.write((string as? NSAttributedString)?.string ?? string as? String ?? "")
    }

    func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        marked = (string as? NSAttributedString)?.string ?? string as? String ?? ""
    }

    func unmarkText() { marked = "" }
    func selectedRange() -> NSRange { NSRange(location: 0, length: 0) }
    func markedRange() -> NSRange { marked.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: marked.utf16.count) }
    func hasMarkedText() -> Bool { !marked.isEmpty }
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func characterIndex(for point: NSPoint) -> Int { NSNotFound }

    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        guard let window else { return .zero }
        return NSRect(origin: window.convertPoint(toScreen: window.mouseLocationOutsideOfEventStream), size: CGSize(width: 1, height: 18))
    }

    override func doCommand(by selector: Selector) {
        // Keys with a meaning travel as keys.
    }
}
