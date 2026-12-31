import AdminLogic
import AppKit
import SelfLook
import SwiftUI

struct TerminalPane: NSViewRepresentable {
    let model: TerminalModel

    func makeNSView(context: Context) -> TerminalView { TerminalView(model: model) }
    func updateNSView(_ view: TerminalView, context: Context) {}
}

/// Draws the command line and turns keys, paste and selection into what it expects.
final class TerminalView: NSView, NSTextInputClient {
    private static let inset: CGFloat = 10
    private static let textSize: CGFloat = 13
    private static let dark = [0x3A4654, 0xFF6F68, 0x3FB950, 0xE3B341, 0x6FA8DC, 0xC792EA, 0x43D3AD, 0xBCC8D0,
                               0x6B7D8B, 0xFF9A94, 0x56CC66, 0xF2CC60, 0x9CC7EE, 0xDDB3F5, 0x7CE8CB, 0xEEF4F7]
    private static let light = [0x1B252D, 0xB3261E, 0x1A7F37, 0x8A5A00, 0x1F5F99, 0x7B3FA0, 0x12715C, 0x5B6B77,
                                0x6B7D8B, 0xC93C37, 0x2DA44E, 0x9A6700, 0x2B78BD, 0x9150B8, 0x1A8A70, 0x33424D]

    private struct Spot: Equatable {
        var line: Int
        var column: Int
    }

    private let model: TerminalModel
    private let font = NSFont(name: "IBMPlexMono-Medium", size: TerminalView.textSize)
        ?? NSFont.monospacedSystemFont(ofSize: TerminalView.textSize, weight: .medium)
    private let cell: CGSize
    private var scrolledBack = 0
    private var scrollRest: CGFloat = 0
    private var anchor: Spot?
    private var caret: Spot?
    private var marked = ""

    init(model: TerminalModel) {
        self.model = model
        let width = ("M" as NSString).size(withAttributes: [.font: font]).width
        cell = CGSize(width: width, height: ceil(font.ascender - font.descender + font.leading) + 2)
        super.init(frame: .zero)
        model.onChange = { [weak self] added in
            guard let self else { return }
            // Someone who reads further up keeps the place while new lines arrive.
            if self.scrolledBack > 0 { self.scrolledBack = min(self.model.screen.historyCount, self.scrolledBack + added) }
            self.needsDisplay = true
        }
        setAccessibilityElement(true)
        setAccessibilityRole(.textArea)
        setAccessibilityLabel(Texts.terminal)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func becomeFirstResponder() -> Bool { needsDisplay = true; return true }
    override func resignFirstResponder() -> Bool { needsDisplay = true; return true }
    override func viewDidChangeEffectiveAppearance() { needsDisplay = true }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .iBeam) }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window?.makeFirstResponder(self)
    }

    /// Screen readers read the visible lines.
    override func accessibilityValue() -> Any? {
        (0..<model.screen.rows).map { model.screen.text(ofLine: firstLine + $0) }.joined(separator: "\n")
    }

    override func setFrameSize(_ size: NSSize) {
        super.setFrameSize(size)
        guard size.width > 0, size.height > 0 else { return }
        let cols = min(500, max(20, Int((size.width - 2 * Self.inset) / cell.width)))
        let rows = min(200, max(5, Int((size.height - 2 * Self.inset) / cell.height)))
        // Not in the middle of the layout.
        DispatchQueue.main.async { [weak self] in self?.model.resize(cols: cols, rows: rows) }
    }

    private var firstLine: Int { model.screen.historyCount - min(scrolledBack, model.screen.historyCount) }

    // MARK: - Drawing

    private func colour(_ number: Int, _ usual: Color) -> NSColor {
        guard number >= 0 else { return NSColor(usual) }
        let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        let rgb = TerminalScreen.rgb(number, basic: isDark ? Self.dark : Self.light)
        return NSColor(srgbRed: CGFloat(rgb >> 16 & 255) / 255, green: CGFloat(rgb >> 8 & 255) / 255, blue: CGFloat(rgb & 255) / 255, alpha: 1)
    }

    private func place(_ from: Int, _ to: Int, row: Int) -> NSRect {
        NSRect(x: Self.inset + CGFloat(from) * cell.width, y: Self.inset + CGFloat(row) * cell.height,
               width: CGFloat(to - from) * cell.width, height: cell.height)
    }

    override func draw(_ dirty: NSRect) {
        NSColor(Theme.card).setFill()
        bounds.fill()
        let screen = model.screen
        for row in 0..<screen.rows { draw(screen.line(firstLine + row), index: firstLine + row, row: row) }
        guard screen.isCursorVisible, scrolledBack == 0 else { return }
        let spot = place(screen.cursorX, screen.cursorX + 1, row: screen.cursorY)
        NSColor(Theme.accent).set()
        if window?.firstResponder === self { NSRect(x: spot.minX, y: spot.minY, width: 2, height: spot.height).fill() } else { spot.frame() }
        if !marked.isEmpty {
            (marked as NSString).draw(at: spot.origin, withAttributes: [
                .font: font, .foregroundColor: NSColor(Theme.text), .underlineStyle: NSUnderlineStyle.single.rawValue,
            ])
        }
    }

    private func draw(_ line: [Cell], index: Int, row: Int) {
        var at = 0
        while at < line.count {
            let first = line[at]
            var end = at + 1
            // Wide and unusual signs stand alone, so that everything stays in its column.
            if first.sign < 0x250 {
                while end < line.count, line[end].sign < 0x250, line[end].fore == first.fore, line[end].back == first.back,
                      line[end].style == first.style { end += 1 }
            } else if end < line.count, line[end].style.contains(.tail) {
                end += 1
            }
            draw(line[at..<end], from: at, to: end, row: row)
            at = end
        }
        if let range = selection(in: index, columns: line.count) {
            NSColor(Theme.accent).withAlphaComponent(0.35).setFill()
            place(range.lowerBound, range.upperBound, row: row).fill(using: .sourceOver)
        }
    }

    private func draw(_ cells: ArraySlice<Cell>, from: Int, to: Int, row: Int) {
        guard let first = cells.first else { return }
        let style = first.style
        let isTurned = style.contains(.inverse)
        let fore = isTurned ? colour(first.back, Theme.card) : colour(first.fore, Theme.text)
        let spot = place(from, to, row: row)
        if isTurned || first.back >= 0 {
            (isTurned ? colour(first.fore, Theme.text) : colour(first.back, Theme.card)).setFill()
            spot.fill()
        }
        let text = cells.filter { !$0.style.contains(.tail) }.map(\.text).joined()
        guard style.contains(.underline) || text.contains(where: { $0 != " " }) else { return }
        var look: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: style.contains(.faint) ? fore.withAlphaComponent(0.6) : fore]
        // The font has one weight here; a heavier outline stands for bold.
        if style.contains(.bold) { look[.strokeWidth] = -3 }
        if style.contains(.italic) { look[.obliqueness] = 0.18 }
        if style.contains(.underline) { look[.underlineStyle] = NSUnderlineStyle.single.rawValue }
        (text as NSString).draw(at: spot.origin, withAttributes: look)
    }

    // MARK: - Keys

    private func type(_ text: String) {
        scrolledBack = 0
        anchor = nil
        caret = nil
        needsDisplay = true
        model.type(text)
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, window?.firstResponder === self else { return false }
        let held = KeyPlan.Modifiers(event.modifierFlags)
        guard held.contains(.command), !held.contains(.control) else { return false }
        switch event.charactersIgnoringModifiers?.lowercased() {
        case "c": copyText()
        case "v": pasteText()
        // Command and W would close the whole session here.
        case "w": break
        default: return false
        }
        return true
    }

    override func keyDown(with event: NSEvent) {
        let held = KeyPlan.Modifiers(event.modifierFlags)
        if marked.isEmpty, held.contains(.shift), event.keyCode == 116 || event.keyCode == 121 {
            return scroll(lines: event.keyCode == 116 ? model.screen.rows - 1 : 1 - model.screen.rows)
        }
        if marked.isEmpty, let sequence = TerminalKeys.sequence(
            key: event.keyCode, letter: event.charactersIgnoringModifiers ?? "", held: held,
            usesApplicationCursor: model.screen.usesApplicationCursor) {
            return type(sequence)
        }
        interpretKeyEvents([event])
    }

    private func pasteText() {
        guard let text = NSPasteboard.general.string(forType: .string), !text.isEmpty else { return }
        type(TerminalKeys.paste(text, isBracketed: model.screen.bracketsPaste))
    }

    private func copyText() {
        let text = selectedText
        guard !text.isEmpty else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func insertText(_ string: Any, replacementRange: NSRange) {
        marked = ""
        let text = (string as? NSAttributedString)?.string ?? string as? String ?? ""
        if !text.isEmpty { type(text) }
    }

    func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        marked = (string as? NSAttributedString)?.string ?? string as? String ?? ""
        needsDisplay = true
    }

    func unmarkText() {
        marked = ""
        needsDisplay = true
    }

    func selectedRange() -> NSRange { NSRange(location: 0, length: 0) }
    func markedRange() -> NSRange { marked.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: marked.utf16.count) }
    func hasMarkedText() -> Bool { !marked.isEmpty }
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func characterIndex(for point: NSPoint) -> Int { NSNotFound }

    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        let spot = convert(place(model.screen.cursorX, model.screen.cursorX + 1, row: model.screen.cursorY), to: nil)
        return window?.convertToScreen(spot) ?? .zero
    }

    override func doCommand(by selector: Selector) {
        // All keys with a meaning went another way.
    }

    // MARK: - Mouse

    private func scroll(lines: Int) {
        scrolledBack = min(model.screen.historyCount, max(0, scrolledBack + lines))
        needsDisplay = true
    }

    override func scrollWheel(with event: NSEvent) {
        scrollRest += event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / cell.height : event.scrollingDeltaY.sign == .minus ? -3 : 3
        let lines = Int(scrollRest)
        scrollRest -= CGFloat(lines)
        if lines != 0 { scroll(lines: lines) }
    }

    private func spot(_ event: NSEvent) -> Spot {
        let point = convert(event.locationInWindow, from: nil)
        let row = min(model.screen.rows - 1, max(0, Int((point.y - Self.inset) / cell.height)))
        let column = min(model.screen.cols, max(0, Int(((point.x - Self.inset) / cell.width).rounded())))
        return Spot(line: firstLine + row, column: column)
    }

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        anchor = spot(event)
        caret = anchor
        needsDisplay = true
    }

    override func mouseDragged(with event: NSEvent) {
        caret = spot(event)
        needsDisplay = true
    }

    private var ends: (first: Spot, last: Spot)? {
        guard let anchor, let caret, anchor != caret else { return nil }
        let isForward = (anchor.line, anchor.column) < (caret.line, caret.column)
        return isForward ? (first: anchor, last: caret) : (first: caret, last: anchor)
    }

    private func selection(in line: Int, columns: Int) -> Range<Int>? {
        guard let (first, last) = ends, line >= first.line, line <= last.line else { return nil }
        let from = line == first.line ? min(first.column, columns) : 0
        let to = line == last.line ? min(last.column, columns) : columns
        return from < to ? from..<to : nil
    }

    private var selectedText: String {
        guard let (first, last) = ends else { return "" }
        return (first.line...min(last.line, model.screen.totalLines - 1)).map { line in
            selection(in: line, columns: model.screen.cols).map { model.screen.text(ofLine: line, from: $0.lowerBound, to: $0.upperBound) } ?? ""
        }
        .joined(separator: "\n")
    }
}

extension KeyPlan.Modifiers {
    init(_ flags: NSEvent.ModifierFlags) {
        self = []
        if flags.contains(.shift) { insert(.shift) }
        if flags.contains(.control) { insert(.control) }
        if flags.contains(.option) { insert(.option) }
        if flags.contains(.command) { insert(.command) }
    }
}
