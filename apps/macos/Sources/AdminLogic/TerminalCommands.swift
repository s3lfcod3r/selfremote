import Foundation

/// The commands between ESC [ and a letter.
extension TerminalScreen {
    private static let mostCount = 100_000

    mutating func finishCommand(_ sign: Unicode.Scalar) {
        var body = sequence
        var mark: Character?
        if let first = body.first, "?>=<".contains(first) {
            mark = first
            body.removeFirst()
        }
        // A sign like "$", " " or "!" makes it another command, none of which is needed.
        guard !body.unicodeScalars.contains(where: { (32...47).contains($0.value) }) else { return }
        let numbers = body.split(separator: ";", omittingEmptySubsequences: false)
            .map { part in Int(part.prefix { $0 != ":" }) ?? 0 }
        if mark == "?" { setMode(sign, numbers) } else if mark == nil { run(sign, numbers, body) }
    }

    private mutating func run(_ sign: Unicode.Scalar, _ numbers: [Int], _ body: String) {
        func number(_ at: Int, _ otherwise: Int = 1) -> Int {
            at < numbers.count && numbers[at] > 0 ? min(numbers[at], Self.mostCount) : otherwise
        }
        let first = numbers.first ?? 0
        switch sign {
        case "A": move(cursorX, max(cursorY >= top ? top : 0, cursorY - number(0)))
        case "B", "e": move(cursorX, min(cursorY <= bottom ? bottom : rows - 1, cursorY + number(0)))
        case "C", "a": move(cursorX + number(0), cursorY)
        case "D": move(cursorX - number(0), cursorY)
        case "E": move(0, cursorY + number(0))
        case "F": move(0, cursorY - number(0))
        case "G", "`": move(number(0) - 1, cursorY)
        case "d": move(cursorX, number(0) - 1)
        case "H", "f": move(number(1) - 1, number(0) - 1)
        case "J": eraseScreen(first)
        case "K": eraseLine(first)
        case "X": erase(cursorY, cursorX, cursorX + number(0))
        case "P": deleteSigns(number(0))
        case "@": insertSigns(number(0))
        case "L": if isInRegion { shiftDown(from: cursorY, number(0)) }
        case "M": if isInRegion { shiftUp(from: cursorY, number(0), keepsHistory: false) }
        case "S": scrollUp(number(0))
        case "T": shiftDown(from: top, number(0))
        case "r": setRegion(number(0) - 1, number(1, rows) - 1)
        case "s": saved = (cursorX, cursorY, pen)
        case "u": restoreCursor()
        case "m": setPen(body)
        case "n":
            if first == 6 { replies.append("\u{1B}[\(cursorY + 1);\(cursorX + 1)R") }
            if first == 5 { replies.append("\u{1B}[0n") }
        case "c": replies.append("\u{1B}[?61;22c")
        default: break
        }
    }

    private var isInRegion: Bool { (top...bottom).contains(cursorY) }

    private mutating func setMode(_ sign: Unicode.Scalar, _ numbers: [Int]) {
        guard sign == "h" || sign == "l" else { return }
        let isOn = sign == "h"
        for mode in numbers {
            switch mode {
            case 1: usesApplicationCursor = isOn
            case 7: wraps = isOn
            case 25: isCursorVisible = isOn
            case 2004: bracketsPaste = isOn
            case 47, 1047, 1049: switchScreen(isOn)
            default: break
            }
        }
    }

    /// Programs that fill the window use a second screen without history.
    private mutating func switchScreen(_ isOther: Bool) {
        guard isOther != (mainScreen != nil) else { return }
        if isOther {
            saved = (cursorX, cursorY, pen)
            mainScreen = screen
            screen = Array(repeating: Array(repeating: .blank, count: cols), count: rows)
        } else if let main = mainScreen {
            screen = main
            mainScreen = nil
            restoreCursor()
        }
        top = 0
        bottom = rows - 1
    }

    private mutating func setRegion(_ first: Int, _ last: Int) {
        let last = min(last, rows - 1)
        guard first < last else { return }
        top = first
        bottom = last
        move(0, 0)
    }

    private mutating func erase(_ row: Int, _ from: Int, _ to: Int) {
        let end = min(to, cols)
        guard from < end else { return }
        for column in from..<end { screen[row][column] = fill }
    }

    private mutating func eraseLine(_ mode: Int) {
        isWrapPending = false
        erase(cursorY, mode == 0 ? cursorX : 0, mode == 1 ? cursorX + 1 : cols)
    }

    private mutating func eraseScreen(_ mode: Int) {
        if mode == 3 { return history.removeAll() }
        if mode != 2 { eraseLine(mode) }
        let (from, to) = (mode == 0 ? cursorY + 1 : 0, mode == 1 ? cursorY : rows)
        guard from < to else { return }
        for row in from..<to { erase(row, 0, cols) }
    }

    private mutating func deleteSigns(_ count: Int) {
        let count = min(count, cols - cursorX)
        screen[cursorY].removeSubrange(cursorX..<(cursorX + count))
        screen[cursorY].append(contentsOf: Array(repeating: fill, count: count))
    }

    private mutating func insertSigns(_ count: Int) {
        let count = min(count, cols - cursorX)
        screen[cursorY].removeLast(count)
        screen[cursorY].insert(contentsOf: Array(repeating: fill, count: count), at: cursorX)
    }

    private mutating func setPen(_ body: String) {
        // "38:2::r:g:b" is the same as "38;2;r;g;b"; the empty part is a colour space nobody uses.
        let marks = body.replacingOccurrences(of: "::", with: ":")
        let numbers = marks.split(omittingEmptySubsequences: false) { $0 == ";" || $0 == ":" }.map { Int($0) ?? 0 }
        var at = 0
        while at < numbers.count {
            let number = numbers[at]
            switch number {
            case 0: pen = .blank
            case 1: pen.style.insert(.bold)
            case 2: pen.style.insert(.faint)
            case 3: pen.style.insert(.italic)
            case 4: pen.style.insert(.underline)
            case 7: pen.style.insert(.inverse)
            case 22: pen.style.subtract([.bold, .faint])
            case 23: pen.style.remove(.italic)
            case 24: pen.style.remove(.underline)
            case 27: pen.style.remove(.inverse)
            case 30...37: pen.fore = number - 30
            case 38: pen.fore = Self.colour(numbers, &at) ?? pen.fore
            case 39: pen.fore = -1
            case 40...47: pen.back = number - 40
            case 48: pen.back = Self.colour(numbers, &at) ?? pen.back
            case 49: pen.back = -1
            case 90...97: pen.fore = number - 82
            case 100...107: pen.back = number - 92
            default: break
            }
            at += 1
        }
    }

    private static func colour(_ numbers: [Int], _ at: inout Int) -> Int? {
        if at + 2 < numbers.count, numbers[at + 1] == 5 {
            at += 2
            return numbers[at] & 255
        }
        if at + 4 < numbers.count, numbers[at + 1] == 2 {
            at += 4
            return 0x1000000 | (numbers[at - 2] & 255) << 16 | (numbers[at - 1] & 255) << 8 | (numbers[at] & 255)
        }
        return nil
    }
}

extension TerminalScreen {
    /// RGB of a palette number. `basic` holds the first sixteen.
    public static func rgb(_ colour: Int, basic: [Int]) -> Int {
        if colour >= 0x1000000 { return colour & 0xFFFFFF }
        if colour < 16 { return basic[max(0, colour)] }
        if colour >= 232 { return (8 + (colour - 232) * 10) * 0x010101 }
        func level(_ step: Int) -> Int { step == 0 ? 0 : 55 + step * 40 }
        let place = colour - 16
        return level(place / 36) << 16 | level(place / 6 % 6) << 8 | level(place % 6)
    }
}
