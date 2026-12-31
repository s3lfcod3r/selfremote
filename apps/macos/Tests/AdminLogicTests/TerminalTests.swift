@testable import AdminLogic
import XCTest

final class TerminalTests: XCTestCase {
    private func screen(_ text: String, cols: Int = 20, rows: Int = 4) -> TerminalScreen {
        var screen = TerminalScreen(cols: cols, rows: rows)
        screen.feed(Data(text.utf8))
        return screen
    }

    private func lines(_ screen: TerminalScreen) -> [String] { (0..<screen.totalLines).map { screen.text(ofLine: $0) } }

    func testWriting() {
        XCTAssertEqual(lines(screen("one\r\ntwo")), ["one", "two", "", ""])
        XCTAssertEqual(lines(screen("abc\u{8}X")).first, "abX")
        XCTAssertEqual(lines(screen("0123456789", cols: 5)), ["01234", "56789", "", ""])
        XCTAssertEqual(screen("1\r\n2\r\n3\r\n4\r\n5").historyCount, 1)
    }

    func testCommands() {
        XCTAssertEqual(lines(screen("hello\u{1B}[2J\u{1B}[Hx")).first, "x")
        XCTAssertEqual(lines(screen("hello\r\u{1B}[Kx")).first, "x")
        XCTAssertEqual(lines(screen("\u{1B}[2;3HX"))[1], "  X")
        XCTAssertEqual(lines(screen("\u{1B}]0;a title\u{7}x")).first, "x")
        XCTAssertEqual(lines(screen("main\u{1B}[?1049hother\u{1B}[?1049l")).first, "main")
        let red = screen("\u{1B}[31mr\u{1B}[0mn").line(0)
        XCTAssertEqual(red[0].fore, 1)
        XCTAssertNotEqual(red[1].fore, 1)
        var asked = screen("ab\u{1B}[6n")
        XCTAssertEqual(asked.takeReplies(), ["\u{1B}[1;3R"])
        XCTAssertTrue(asked.takeReplies().isEmpty)
    }

    func testCutLetters() {
        var screen = TerminalScreen(cols: 10, rows: 2)
        for byte in Data("Grüße €".utf8) { screen.feed(Data([byte])) }
        XCTAssertEqual(screen.text(ofLine: 0), "Grüße €")
    }

    /// What comes from the other computer must never stop the program.
    func testNonsense() {
        var numbers = SystemRandomNumberGenerator()
        for _ in 0..<200 {
            var screen = TerminalScreen(cols: 12, rows: 5)
            let signs = Array("\u{1B}[]?;0123456789ABCDHJKLMPSTXmhlrsu@\r\n\t \u{7}\u{8}äあ".unicodeScalars)
            let text = String(String.UnicodeScalarView((0..<400).map { _ in signs.randomElement(using: &numbers)! }))
            screen.feed(Data(text.utf8))
            screen.resize(cols: Int.random(in: 1...30, using: &numbers), rows: Int.random(in: 1...10, using: &numbers))
            screen.feed(Data((0..<200).map { _ in UInt8.random(in: 0...255, using: &numbers) }))
            XCTAssertTrue((0..<screen.cols).contains(screen.cursorX) && (0..<screen.rows).contains(screen.cursorY))
            for line in 0..<screen.rows { XCTAssertEqual(screen.line(screen.historyCount + line).count, screen.cols) }
        }
    }

    func testKeys() {
        func key(_ code: UInt16, _ letter: String = "", _ held: KeyPlan.Modifiers = [], _ application: Bool = false) -> String? {
            TerminalKeys.sequence(key: code, letter: letter, held: held, usesApplicationCursor: application)
        }
        XCTAssertEqual(key(36), "\r")
        XCTAssertEqual(key(126), "\u{1B}[A")
        XCTAssertEqual(key(126, "", [], true), "\u{1B}OA")
        XCTAssertEqual(key(124, "", .control), "\u{1B}[1;5C")
        XCTAssertEqual(key(8, "c", .control), "\u{3}")
        XCTAssertNil(key(0, "a"))
        XCTAssertEqual(TerminalKeys.paste("a\r\nb\u{1B}[201~", isBracketed: true), "\u{1B}[200~a\rb[201~\u{1B}[201~")
    }
}
