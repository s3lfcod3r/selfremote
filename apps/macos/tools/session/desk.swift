// Hands and eyes of the session test on the Mac: finds and clicks buttons like a person, and opens a window that
// writes down what reaches it. Only for tests, never part of the program.
//   desk rights | screen | mouse | return | click <x> <y> | texts <pid> | find <pid> button|switch <text> | window <pid> | stage <log>
import AppKit
import ApplicationServices

func say(_ value: Any) {
    let data = try! JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed, .sortedKeys])
    print(String(decoding: data, as: UTF8.self))
}

func box(_ rect: CGRect) -> [String: Double] {
    ["x": Double(rect.minX), "y": Double(rect.minY), "width": Double(rect.width), "height": Double(rect.height)]
}

// MARK: - Reading a window through accessibility

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func children(_ element: AXUIElement, _ name: String = kAXChildrenAttribute) -> [AXUIElement] {
    (attribute(element, name) as? [AXUIElement]) ?? []
}

func frame(_ element: AXUIElement) -> CGRect? {
    guard let place = attribute(element, kAXPositionAttribute), let size = attribute(element, kAXSizeAttribute),
          CFGetTypeID(place) == AXValueGetTypeID(), CFGetTypeID(size) == AXValueGetTypeID() else { return nil }
    var rect = CGRect.zero
    guard AXValueGetValue(place as! AXValue, .cgPoint, &rect.origin),
          AXValueGetValue(size as! AXValue, .cgSize, &rect.size) else { return nil }
    return rect
}

func ownTexts(_ element: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute]
        .compactMap { attribute(element, $0) as? String }
        .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
        .filter { !$0.isEmpty }
}

func walk(_ element: AXUIElement, depth: Int = 0, _ visit: (AXUIElement) -> Void) {
    guard depth < 40 else { return }
    visit(element)
    for child in children(element) { walk(child, depth: depth + 1, visit) }
}

func allTexts(_ element: AXUIElement) -> [String] {
    var found: [String] = []
    walk(element) { found += ownTexts($0) }
    return found
}

func windows(_ pid: pid_t) -> [AXUIElement] { children(AXUIElementCreateApplication(pid), kAXWindowsAttribute) }

func find(_ pid: pid_t, kind: String, text: String) -> CGRect? {
    let roles = kind == "switch" ? ["AXCheckBox", "AXSwitch", "AXToggle"] : ["AXButton", "AXRadioButton"]
    var exact: CGRect?
    var similar: CGRect?
    for window in windows(pid) {
        walk(window) { element in
            let names = [kAXRoleAttribute, kAXSubroleAttribute].compactMap { attribute(element, $0) as? String }
            guard names.contains(where: { roles.contains($0) }), let place = frame(element), place.width > 0 else { return }
            let texts = allTexts(element)
            // The name of a switch may stand next to it; the test has only one of them.
            if texts.contains(text) || kind == "switch" { exact = exact ?? place }
            if texts.contains(where: { $0.hasPrefix(text) }) { similar = similar ?? place }
        }
    }
    return exact ?? similar
}

/// The largest window of a program, for a picture of it.
func windowNumber(_ pid: pid_t) -> Int? {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    func area(_ window: [String: Any]) -> Double {
        let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
        return (bounds["Width"] ?? 0) * (bounds["Height"] ?? 0)
    }
    return list.filter { $0[kCGWindowOwnerPID as String] as? Int == Int(pid) }
        .max { area($0) < area($1) }?[kCGWindowNumber as String] as? Int
}

// MARK: - A normal click

func click(_ point: CGPoint) {
    for (type, wait) in [(CGEventType.mouseMoved, 80_000), (.leftMouseDown, 60_000), (.leftMouseUp, 60_000)] {
        CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)?.post(tap: .cghidEventTap)
        usleep(useconds_t(wait))
    }
}

func pressReturn() {
    for isDown in [true, false] {
        CGEvent(keyboardEventSource: nil, virtualKey: 36, keyDown: isDown)?.post(tap: .cghidEventTap)
        usleep(60_000)
    }
}

// MARK: - The window that is looked at and controlled

/// Counts the clicks. The magenta square shows the other side that it really sees this screen.
final class ClickArea: NSView {
    var onClick: ((NSPoint) -> Void)?
    override var isFlipped: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) { onClick?(NSEvent.mouseLocation) }
    override func draw(_ dirtyRect: NSRect) {
        NSColor(srgbRed: 1, green: 0, blue: 1, alpha: 1).setFill()
        bounds.fill()
    }
}

@MainActor
final class Stage: NSObject, NSApplicationDelegate, NSTextViewDelegate {
    static let shared = Stage()
    private static let size = NSSize(width: 440, height: 400)
    var log = FileHandle.nullDevice
    private var window: NSWindow!
    private let text = NSTextView(frame: NSRect(x: 0, y: 0, width: 220, height: 100))
    private let area = ClickArea(frame: NSRect(x: 20, y: 280, width: 100, height: 100))

    private func write(_ value: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: value, options: .sortedKeys) else { return }
        log.write(data + Data("\n".utf8))
    }

    /// Points from the top left corner of the main screen, as mouse events count them.
    private func global(_ point: NSPoint) -> [Double] {
        [Double(point.x), Double(CGDisplayBounds(CGMainDisplayID()).height - point.y)]
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Without this menu Command and V would do nothing.
        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        let (bar, first, second) = (NSMenu(), NSMenuItem(), NSMenuItem())
        first.submenu = NSMenu()
        second.submenu = edit
        bar.items = [first, second]
        NSApp.mainMenu = bar

        let visible = NSScreen.main!.visibleFrame
        window = NSWindow(contentRect: NSRect(x: visible.minX + 16, y: visible.maxY - Self.size.height - 50,
                                              width: Self.size.width, height: Self.size.height),
                          styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Test"
        window.isReleasedWhenClosed = false
        let content = window.contentView!
        content.wantsLayer = true
        // The system puts its questions into the middle of the screen, so both stay at the left.
        text.setFrameOrigin(NSPoint(x: 135, y: 280))
        text.font = .systemFont(ofSize: 18)
        text.isRichText = false
        text.isAutomaticQuoteSubstitutionEnabled = false
        text.isAutomaticDashSubstitutionEnabled = false
        text.isAutomaticTextReplacementEnabled = false
        text.isAutomaticSpellingCorrectionEnabled = false
        text.isContinuousSpellCheckingEnabled = false
        text.delegate = self
        area.onClick = { [weak self] point in
            guard let self else { return }
            self.write(["click": self.global(point)])
        }
        content.addSubview(text)
        content.addSubview(area)
        move(in: content.layer!)
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(text)
        NSApp.activate(ignoringOtherApps: true)
        write(["text_at": global(middle(of: text)), "click_at": global(middle(of: area))])
    }

    private func middle(of view: NSView) -> NSPoint {
        let inWindow = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
        return window.convertPoint(toScreen: inWindow)
    }

    /// Something new in every picture, drawn by the system itself.
    private func move(in layer: CALayer) {
        for row in 0..<10 {
            let bar = CALayer()
            bar.frame = CGRect(x: 0, y: 10 + row * 25, width: 60, height: 20)
            bar.backgroundColor = NSColor(hue: CGFloat(row) / 10, saturation: 0.8, brightness: 0.9, alpha: 1).cgColor
            layer.addSublayer(bar)
            let way = CABasicAnimation(keyPath: "position.x")
            way.fromValue = 30
            way.toValue = Double(Self.size.width - 30)
            way.duration = 0.8 + Double(row) * 0.13
            way.autoreverses = true
            way.repeatCount = .infinity
            bar.add(way, forKey: "way")
        }
    }

    func textDidChange(_ notification: Notification) { write(["text": text.string]) }
}

// MARK: - Words

let words = Array(CommandLine.arguments.dropFirst())
let pid = words.count > 1 ? pid_t(words[1]) ?? 0 : 0
switch words.first ?? "" {
case "rights":
    say(["screen": CGPreflightScreenCaptureAccess(), "input": AXIsProcessTrusted()])
case "screen":
    say(box(CGDisplayBounds(CGMainDisplayID())))
case "mouse":
    let at = CGEvent(source: nil)?.location ?? .zero
    say([Double(at.x), Double(at.y)])
case "return":
    pressReturn()
case "click" where words.count == 3:
    click(CGPoint(x: Double(words[1])!, y: Double(words[2])!))
case "texts":
    say(windows(pid).flatMap(allTexts))
case "find" where words.count == 4:
    if let place = find(pid, kind: words[2], text: words[3]) { say(box(place)) } else { say(NSNull()) }
case "window":
    if let number = windowNumber(pid) { say(number) } else { say(NSNull()) }
case "stage" where words.count == 2:
    guard FileManager.default.createFile(atPath: words[1], contents: nil), let log = FileHandle(forWritingAtPath: words[1]) else { exit(1) }
    MainActor.assumeIsolated {
        Stage.shared.log = log
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.delegate = Stage.shared
        NSApplication.shared.run()
    }
default:
    FileHandle.standardError.write(Data("desk: unknown words\n".utf8))
    exit(2)
}
