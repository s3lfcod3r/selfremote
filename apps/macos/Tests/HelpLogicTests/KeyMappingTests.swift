import HelpLogic
import XCTest

final class KeyMappingTests: XCTestCase {
    private typealias Stroke = KeyMapping.Stroke
    private let (shift, control, alt, windows): (UInt32, UInt32, UInt32, UInt32) = (1, 2, 4, 8)

    func testShortcutsOfWindows() {
        let cases: [(UInt32, UInt32, Stroke?)] = [
            (9, control, Stroke(key: 9, modifiers: .command)), // paste
            (6, control | shift, Stroke(key: 6, modifiers: [.command, .shift])), // redo
            (48, alt, Stroke(key: 48, modifiers: .command)), // next program
            (48, control, Stroke(key: 48, modifiers: .control)), // next tab
            (118, alt, Stroke(key: 12, modifiers: .command)), // quit
            (53, control | shift, Stroke(key: 53, modifiers: [.command, .option])), // task manager
            (55, 0, Stroke(key: 49, modifiers: .command)), // Windows key
            (123, control, Stroke(key: 123, modifiers: .option)), // word to the left
            (115, 0, Stroke(key: 123, modifiers: .command)), // start of the line
            (119, control, Stroke(key: 125, modifiers: .command)), // end of the text
            (9, windows, Stroke(key: 9, modifiers: .command)),
            (76, 0, Stroke(key: 36, modifiers: [])),
            (124, shift, Stroke(key: 124, modifiers: .shift)),
            (117, control | alt, nil),
            (59, control, nil),
            (4000, 0, nil),
        ]
        for (key, modifiers, expected) in cases {
            XCTAssertEqual(KeyMapping.translate(key: key, modifiers: modifiers), expected, "\(key) \(modifiers)")
        }
    }

    func testSmallScrollsAddUp() {
        var steps = ScrollSteps()
        var sum: Int32 = 0
        for _ in 0..<20 { sum += steps.take(deltaX: 0, deltaY: 0.1, isContinuous: true).y }
        XCTAssertTrue((6...7).contains(sum), "\(sum)")
        XCTAssertEqual(steps.take(deltaX: -3, deltaY: .nan, isContinuous: false).x, -3)
        XCTAssertEqual(steps.take(deltaX: 1e30, deltaY: 0, isContinuous: false).x, 4000)
    }
}
