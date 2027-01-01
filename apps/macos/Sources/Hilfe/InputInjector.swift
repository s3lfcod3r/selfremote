import AppKit
import HelpLogic

/// Plays mouse and keyboard of the other side, but only as long as the core says that control is allowed.
final class InputInjector: @unchecked Sendable {
    private enum MouseEvent { static let move = 0, down = 1, up = 2, drag = 3 }

    private static let textPiece = 16
    // Some programs miss a click that is over too soon.
    private static let shortestClick = 0.016
    private static let settleTime: useconds_t = 8_000
    private static let modifierKeys: [(flag: CGEventFlags, key: CGKeyCode)] = [
        (.maskCommand, 55), (.maskControl, 59), (.maskAlternate, 58), (.maskShift, 56),
    ]

    private let isAllowed: @Sendable () -> Bool
    private let onPointer: @Sendable () -> Void
    private let queue = DispatchQueue(label: "selfremote.input", qos: .userInteractive)
    private let source = CGEventSource(stateID: .privateState)

    private var heldKeys: [UInt16: KeyMapping.Stroke] = [:]
    private var heldButtons: [Int: CGPoint] = [:]
    private var pressedModifiers: CGEventFlags = []
    private var lastPoint: CGPoint?
    private var lastDown = 0.0
    private var scroll = ScrollSteps()
    /// The screen the other side sees. Nil as long as nothing is recorded, then it is the main one.
    private var display: CGDirectDisplayID?

    init(isAllowed: @escaping @Sendable () -> Bool, onPointer: @escaping @Sendable () -> Void) {
        self.isAllowed = isAllowed
        self.onPointer = onPointer
    }

    /// Checked again right before every event: one that waited in the queue must not slip through afterwards.
    func play(_ event: ControlEvent) {
        queue.async { [self] in
            guard isAllowed() else { return }
            switch event.type {
            case "mouse": mouse(event)
            case "scroll": wheel(event)
            case "key": key(event)
            case "text_commit": write(event.text ?? "")
            default: break
            }
        }
    }

    /// In order with the keys, so that "paste" finds the new text.
    func after(_ work: @escaping @Sendable () -> Void) { queue.async(execute: work) }

    /// Once input is refused, the "key up" of the other side is refused as well.
    func releaseAll() {
        queue.async { [self] in letGo() }
    }

    private func letGo() {
        for (_, stroke) in heldKeys { post(stroke, isDown: false, isRepeat: false) }
        heldKeys.removeAll()
        for (button, point) in heldButtons { click(button, at: point, isDown: false, count: 1, flags: []) }
        heldButtons.removeAll()
        press([])
    }

    /// Nothing stays pressed on the screen that was shown before.
    func use(display next: CGDirectDisplayID) {
        queue.async { [self] in
            guard next != display else { return }
            letGo()
            display = next
        }
    }

    // MARK: - Mouse

    private func mouse(_ event: ControlEvent) {
        guard let point = place(event) else { return }
        onPointer()
        let button = event.button ?? 0
        let flags = Self.flags(KeyMapping.Modifiers(rawValue: (event.modifiers ?? 0) & 15), isClick: true)
        switch event.eventType ?? MouseEvent.move {
        case MouseEvent.move:
            move(to: point, type: .mouseMoved, button: .left, flags: [])
        case MouseEvent.drag:
            let kinds: (CGEventType, CGMouseButton) = button == 1 ? (.rightMouseDragged, .right)
                : button == 2 ? (.otherMouseDragged, .center) : (.leftMouseDragged, .left)
            if heldButtons[button] != nil { heldButtons[button] = point }
            move(to: point, type: kinds.0, button: kinds.1, flags: flags)
        case MouseEvent.down:
            move(to: point, type: .mouseMoved, button: .left, flags: [])
            usleep(Self.settleTime)
            heldButtons[button] = point
            click(button, at: point, isDown: true, count: event.clickCount ?? 1, flags: flags)
            lastDown = ProcessInfo.processInfo.systemUptime
        case MouseEvent.up:
            // Only what was pressed before can be let go.
            guard heldButtons.removeValue(forKey: button) != nil else { return }
            let rest = Self.shortestClick - (ProcessInfo.processInfo.systemUptime - lastDown)
            if rest > 0 { usleep(useconds_t(rest * 1_000_000)) }
            click(button, at: point, isDown: false, count: event.clickCount ?? 1, flags: flags)
        default:
            break
        }
    }

    private func move(to point: CGPoint, type: CGEventType, button: CGMouseButton, flags: CGEventFlags) {
        guard let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: point, mouseButton: button) else { return }
        if let last = lastPoint {
            event.setIntegerValueField(.mouseEventDeltaX, value: Int64((point.x - last.x).rounded()))
            event.setIntegerValueField(.mouseEventDeltaY, value: Int64((point.y - last.y).rounded()))
        }
        lastPoint = point
        event.flags = flags
        event.post(tap: .cghidEventTap)
    }

    private func click(_ button: Int, at point: CGPoint, isDown: Bool, count: Int, flags: CGEventFlags) {
        let kind: (type: CGEventType, button: CGMouseButton) = switch button {
        case 1: (isDown ? .rightMouseDown : .rightMouseUp, .right)
        case 2: (isDown ? .otherMouseDown : .otherMouseUp, .center)
        default: (isDown ? .leftMouseDown : .leftMouseUp, .left)
        }
        guard let event = CGEvent(mouseEventSource: source, mouseType: kind.type, mouseCursorPosition: point, mouseButton: kind.button) else { return }
        event.setIntegerValueField(.mouseEventClickState, value: Int64(min(3, max(1, count))))
        event.flags = flags
        event.post(tap: .cghidEventTap)
    }

    private func wheel(_ event: ControlEvent) {
        guard let point = place(event) else { return }
        let isContinuous = event.isContinuous ?? true
        let steps = scroll.take(deltaX: event.deltaX ?? 0, deltaY: event.deltaY ?? 0, isContinuous: isContinuous)
        guard steps.x != 0 || steps.y != 0 else { return }
        guard let turn = CGEvent(scrollWheelEvent2Source: source, units: isContinuous ? .pixel : .line, wheelCount: 2,
                                 wheel1: steps.y, wheel2: steps.x, wheel3: 0) else { return }
        turn.location = point
        turn.flags = Self.flags(KeyMapping.Modifiers(rawValue: (event.modifiers ?? 0) & 15), isClick: true)
        turn.post(tap: .cghidEventTap)
    }

    /// Points of the shown screen. Nothing outside of it can be reached.
    private func place(_ event: ControlEvent) -> CGPoint? {
        guard let x = event.x, let y = event.y else { return nil }
        return ScreenPlace.global(x: x, y: y, in: CGDisplayBounds(display ?? CGMainDisplayID()))
    }

    // MARK: - Keyboard

    private func key(_ event: ControlEvent) {
        guard let code = event.keyCode, let stroke = KeyMapping.translate(key: code, modifiers: event.modifiers ?? 0),
              let original = UInt16(exactly: code) else { return }
        if event.isDown ?? true {
            heldKeys[original] = stroke
            post(stroke, isDown: true, isRepeat: event.isRepeat ?? false)
        } else {
            // What went down goes up, even if a modifier was let go first.
            guard let held = heldKeys.removeValue(forKey: original) else { return }
            post(held, isDown: false, isRepeat: false)
            if heldKeys.isEmpty { press([]) }
        }
    }

    private func post(_ stroke: KeyMapping.Stroke, isDown: Bool, isRepeat: Bool) {
        let flags = Self.flags(stroke.modifiers, isClick: false)
        if isDown { press(flags) }
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: stroke.key, keyDown: isDown) else { return }
        event.flags = flags.union(InjectedKeyFlags.own(stroke.key))
        if isDown, isRepeat { event.setIntegerValueField(.keyboardEventAutorepeat, value: 1) }
        event.post(tap: .cghidEventTap)
    }

    /// Presses and releases the modifiers themselves, programs like the switcher wait for that.
    private func press(_ wanted: CGEventFlags) {
        for (flag, key) in Self.modifierKeys where pressedModifiers.contains(flag) != wanted.contains(flag) {
            let isDown = wanted.contains(flag)
            if isDown { pressedModifiers.insert(flag) } else { pressedModifiers.remove(flag) }
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: isDown) else { continue }
            event.type = .flagsChanged
            event.flags = pressedModifiers
            event.post(tap: .cghidEventTap)
        }
    }

    private func write(_ text: String) {
        press([])
        var piece: [UniChar] = []
        for character in text {
            let units = Array(String(character).utf16)
            // Letters of two parts and emoji stay together.
            if !piece.isEmpty, piece.count + units.count > Self.textPiece {
                postText(piece)
                piece.removeAll()
            }
            piece += units
        }
        if !piece.isEmpty { postText(piece) }
    }

    private func postText(_ units: [UniChar]) {
        for isDown in [true, false] {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: isDown) else { continue }
            event.flags = []
            event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
            event.post(tap: .cghidEventTap)
        }
    }

    private static func flags(_ held: KeyMapping.Modifiers, isClick: Bool) -> CGEventFlags {
        var flags: CGEventFlags = []
        if held.contains(.shift) { flags.insert(.maskShift) }
        if held.contains(.option) { flags.insert(.maskAlternate) }
        if held.contains(.command) { flags.insert(.maskCommand) }
        // Ctrl and click picks several things on Windows, that is Command here.
        if held.contains(.control) { flags.insert(isClick ? .maskCommand : .maskControl) }
        return flags
    }
}

/// Flags that macOS itself puts on some keys. Without them arrows and function keys do nothing in some programs.
private enum InjectedKeyFlags {
    private static let arrows: Set<UInt16> = [123, 124, 125, 126]
    private static let function: Set<UInt16> = [
        71, 114, 115, 116, 117, 119, 121, 122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80,
    ]
    private static let pad: Set<UInt16> = [65, 67, 69, 75, 76, 78, 81, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92]

    static func own(_ key: UInt16) -> CGEventFlags {
        if arrows.contains(key) { return [.maskSecondaryFn, .maskNumericPad] }
        if function.contains(key) { return .maskSecondaryFn }
        return pad.contains(key) ? .maskNumericPad : []
    }
}
