import Foundation

public struct CellStyle: OptionSet, Hashable, Sendable {
    public let rawValue: UInt8
    public init(rawValue: UInt8) { self.rawValue = rawValue }

    public static let bold = CellStyle(rawValue: 1)
    public static let faint = CellStyle(rawValue: 2)
    public static let italic = CellStyle(rawValue: 4)
    public static let underline = CellStyle(rawValue: 8)
    public static let inverse = CellStyle(rawValue: 16)
    /// Right half of a character that is two cells wide.
    public static let tail = CellStyle(rawValue: 32)
}

/// Colours: -1 is the usual one, 0...255 the palette, from 0x1000000 on RGB.
public struct Cell: Equatable, Sendable {
    public var sign: UInt32 = 32
    public var fore = -1
    public var back = -1
    public var style: CellStyle = []
    public static let blank = Cell()

    public var text: String { Unicode.Scalar(sign).map { String(Character($0)) } ?? " " }
}

/// Text screen of a remote command line, the same as in the admin program for Windows: reads the VT output and keeps
/// the visible cells and the lines that were scrolled away.
public struct TerminalScreen: Sendable {
    public static let mostHistory = 5000
    static let mostSequence = 4096

    enum State { case text, escape, escapeSkip, command, title, titleEscape }

    public internal(set) var cols: Int
    public internal(set) var rows: Int
    public internal(set) var cursorX = 0
    public internal(set) var cursorY = 0
    public internal(set) var isCursorVisible = true
    public internal(set) var usesApplicationCursor = false
    public internal(set) var bracketsPaste = false
    /// Answers the program on the other side asked for: place of the pointer, kind of terminal.
    public internal(set) var replies: [String] = []

    var history: [[Cell]] = []
    var screen: [[Cell]]
    var mainScreen: [[Cell]]?
    var state = State.text
    var sequence = ""
    var pen = Cell.blank
    var top = 0
    var bottom: Int
    var isWrapPending = false
    var wraps = true
    var saved: (x: Int, y: Int, pen: Cell) = (0, 0, .blank)
    private var pending: [UInt8] = []

    public init(cols: Int, rows: Int) {
        self.cols = max(2, cols)
        self.rows = max(2, rows)
        screen = Array(repeating: Array(repeating: .blank, count: self.cols), count: self.rows)
        bottom = self.rows - 1
    }

    public var historyCount: Int { history.count }
    public var totalLines: Int { history.count + rows }

    public func line(_ index: Int) -> [Cell] {
        if index < 0 || index >= totalLines { return [] }
        return index < history.count ? history[index] : screen[index - history.count]
    }

    public func text(ofLine index: Int, from: Int = 0, to: Int = .max) -> String {
        let line = self.line(index)
        let (first, last) = (min(max(0, from), line.count), min(max(0, to), line.count))
        guard first < last else { return "" }
        var text = line[first..<last].filter { !$0.style.contains(.tail) }.map(\.text).joined()
        while text.last == " " { text.removeLast() }
        return text
    }

    public mutating func takeReplies() -> [String] {
        defer { replies.removeAll() }
        return replies
    }

    public mutating func resize(cols newCols: Int, rows newRows: Int) {
        let (newCols, newRows) = (max(2, newCols), max(2, newRows))
        guard newCols != cols || newRows != rows else { return }
        let overflow = max(0, cursorY - (newRows - 1))
        if mainScreen == nil {
            for line in Array(screen.prefix(overflow)) { keep(line) }
        }
        screen = Self.fit(screen, skip: overflow, cols: newCols, rows: newRows)
        mainScreen = mainScreen.map { Self.fit($0, skip: 0, cols: newCols, rows: newRows) }
        cols = newCols
        rows = newRows
        top = 0
        bottom = rows - 1
        cursorY = min(max(0, cursorY - overflow), rows - 1)
        cursorX = min(max(0, cursorX), cols - 1)
        isWrapPending = false
    }

    private static func fit(_ old: [[Cell]], skip: Int, cols: Int, rows: Int) -> [[Cell]] {
        (0..<rows).map { row in
            let line = row + skip < old.count ? Array(old[row + skip].prefix(cols)) : []
            return line + Array(repeating: Cell.blank, count: cols - line.count)
        }
    }

    public mutating func feed(_ data: Data) {
        var bytes = pending
        bytes.append(contentsOf: data)
        // A character that is cut in two waits for its rest.
        let rest = Self.unfinished(bytes)
        pending = Array(bytes.suffix(rest))
        bytes.removeLast(rest)
        for sign in String(decoding: bytes, as: UTF8.self).unicodeScalars { step(sign) }
    }

    private static func unfinished(_ bytes: [UInt8]) -> Int {
        for back in 1...3 where back <= bytes.count {
            let byte = bytes[bytes.count - back]
            if byte & 0xC0 == 0x80 { continue }
            let length = byte >= 0xF0 ? 4 : byte >= 0xE0 ? 3 : byte >= 0xC0 ? 2 : 1
            return length > back ? back : 0
        }
        return 0
    }

    mutating func keep(_ line: [Cell]) {
        history.append(line)
        if history.count > Self.mostHistory { history.removeFirst(history.count - Self.mostHistory) }
    }

    // MARK: - Signs

    private mutating func step(_ sign: Unicode.Scalar) {
        switch state {
        case .text: stepText(sign)
        case .escape: stepEscape(sign)
        case .escapeSkip: state = .text
        case .command: stepCommand(sign)
        case .title:
            // Nobody needs the title of the other side; it is only skipped.
            if sign.value == 7 { state = .text } else if sign.value == 27 { state = .titleEscape }
        case .titleEscape:
            state = .text
            if sign != "\\" { step(sign) }
        }
    }

    private mutating func stepText(_ sign: Unicode.Scalar) {
        if sign.value == 27 { state = .escape } else if sign.value < 32 { control(sign) } else if sign.value != 127 { put(sign.value) }
    }

    private mutating func control(_ sign: Unicode.Scalar) {
        switch sign.value {
        case 13:
            cursorX = 0
            isWrapPending = false
        case 10...12: lineFeed()
        case 8:
            cursorX = max(0, cursorX - 1)
            isWrapPending = false
        case 9: cursorX = min(cols - 1, (cursorX / 8 + 1) * 8)
        default: break
        }
    }

    static func width(of sign: UInt32) -> Int {
        switch sign {
        case 0..<0x300: return 1
        case 0x300...0x36F, 0x200B...0x200D, 0x20E3, 0xFE00...0xFE0F: return 0
        case 0x1100...0x115F, 0x2E80...0xA4CF, 0xAC00...0xD7A3, 0xF900...0xFAFF, 0xFE30...0xFE6F, 0xFF00...0xFF60,
             0xFFE0...0xFFE6, 0x1F300...0x1FAFF, 0x20000...0x3FFFD: return 2
        default: return 1
        }
    }

    private mutating func put(_ sign: UInt32) {
        let width = Self.width(of: sign)
        guard width > 0 else { return }
        if isWrapPending || cursorX + width > cols {
            if wraps {
                cursorX = 0
                lineFeed()
            } else {
                cursorX = cols - width
            }
            isWrapPending = false
        }
        var cell = pen
        cell.sign = sign
        screen[cursorY][cursorX] = cell
        if width == 2 {
            cell.sign = 32
            cell.style.insert(.tail)
            screen[cursorY][cursorX + 1] = cell
        }
        cursorX += width
        if cursorX >= cols {
            cursorX = cols - 1
            isWrapPending = true
        }
    }

    mutating func lineFeed() {
        isWrapPending = false
        if cursorY == bottom { scrollUp(1) } else if cursorY < rows - 1 { cursorY += 1 }
    }

    // MARK: - Moving lines

    var fill: Cell {
        var cell = Cell.blank
        cell.back = pen.back
        return cell
    }

    private var emptyLine: [Cell] { Array(repeating: fill, count: cols) }

    mutating func scrollUp(_ count: Int) { shiftUp(from: top, count, keepsHistory: top == 0 && mainScreen == nil) }

    mutating func shiftUp(from: Int, _ count: Int, keepsHistory: Bool) {
        for _ in 0..<min(count, bottom - from + 1) {
            let gone = screen.remove(at: from)
            if keepsHistory { keep(gone) }
            screen.insert(emptyLine, at: bottom)
        }
    }

    mutating func shiftDown(from: Int, _ count: Int) {
        for _ in 0..<min(count, bottom - from + 1) {
            screen.remove(at: bottom)
            screen.insert(emptyLine, at: from)
        }
    }

    // MARK: - Escape

    private mutating func stepEscape(_ sign: Unicode.Scalar) {
        state = .text
        switch sign {
        case "[":
            sequence = ""
            state = .command
        case "]", "P", "_", "^", "X": state = .title
        case "(", ")", "*", "+", "#", "%": state = .escapeSkip
        case "7": saved = (cursorX, cursorY, pen)
        case "8": restoreCursor()
        case "D": lineFeed()
        case "E":
            cursorX = 0
            lineFeed()
        case "M": if cursorY == top { shiftDown(from: top, 1) } else { move(cursorX, cursorY - 1) }
        case "c": reset()
        default: break
        }
    }

    private mutating func reset() {
        mainScreen = nil
        pen = .blank
        screen = Array(repeating: emptyLine, count: rows)
        top = 0
        bottom = rows - 1
        wraps = true
        isCursorVisible = true
        usesApplicationCursor = false
        bracketsPaste = false
        move(0, 0)
    }

    private mutating func stepCommand(_ sign: Unicode.Scalar) {
        if sign.value == 27 {
            state = .escape
        } else if sign.value < 32 {
            control(sign)
        } else if !(64...126).contains(sign.value) {
            if sequence.utf8.count < Self.mostSequence { sequence.unicodeScalars.append(sign) }
        } else {
            state = .text
            finishCommand(sign)
        }
    }

    mutating func move(_ x: Int, _ y: Int) {
        cursorX = min(max(0, x), cols - 1)
        cursorY = min(max(0, y), rows - 1)
        isWrapPending = false
    }

    mutating func restoreCursor() {
        move(saved.x, saved.y)
        pen = saved.pen
    }
}
