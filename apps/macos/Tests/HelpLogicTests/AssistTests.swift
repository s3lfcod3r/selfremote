import CoreGraphics
import Foundation
import HelpLogic
import XCTest

final class AssistTests: XCTestCase {
    private func received(_ assist: String) -> Assist? {
        ControlEvent.decode(Data(#"{"type":"assist","assist":\#(assist)}"#.utf8))?.assist
    }

    private func again(_ assist: Assist) throws -> Assist? { received(try XCTUnwrap(assist.json)) }

    func testEveryKindSurvivesTheWay() throws {
        var host = AssistHost()
        (host.canChat, host.canInfo, host.isElevated) = (true, true, true)
        host.screens = [AssistScreen(id: 7, name: "DELL", width: 1920, height: 1080, isMain: true)]
        host.screen = 7
        host.wakeMacs = ["aa:bb:cc:dd:ee:0f"]
        let facts = AssistFacts(system: "macOS 15", computer: "Mac", processor: "M4", memoryBytes: 16, memoryFreeBytes: 8,
                                disks: [AssistDisk(name: "HD", totalBytes: 10, freeBytes: 3)], runningS: 60)
        let all: [Assist] = [
            .host(host), .ask(.restart), .answer(AssistAnswer(what: .info, outcome: .done, facts: facts)),
            .answer(AssistAnswer(what: .restart, outcome: .done, number: "123456789")), .text("Hallo\nÜber \"x\""),
            .stroke(AssistStroke(id: 4, points: [0.5, 0.25], isDone: true)), .stroke(.clear), .screen(3),
        ]
        for one in all { XCTAssertEqual(try again(one), one) }
    }

    /// Exactly what crates/selfremote-core/src/assist.rs writes.
    func testReadsTheWordsOfTheCore() {
        let host = received(#"{"kind":"host","can_chat":true,"can_draw":true,"can_info":true,"can_restart":false,"can_elevate":true,"is_elevated":false,"screens":[{"id":2,"name":"DELL","width":1920,"height":1080,"is_main":true}],"screen":2,"wake_macs":["aa:bb:cc:dd:ee:0f"]}"#)
        guard case .host(let offer)? = host else { return XCTFail("no host") }
        XCTAssertTrue(offer.canChat && offer.canDraw && offer.canInfo && offer.canElevate && !offer.canRestart)
        XCTAssertEqual(offer.screens, [AssistScreen(id: 2, name: "DELL", width: 1920, height: 1080, isMain: true)])
        XCTAssertEqual(offer.wakeMacs, ["aa:bb:cc:dd:ee:0f"])
        XCTAssertEqual(received(#"{"kind":"answer","what":"elevate","outcome":"unsupported","number":"","facts":null}"#),
                       .answer(AssistAnswer(what: .elevate, outcome: .unsupported)))
        let facts = received(#"{"kind":"answer","what":"info","outcome":"done","number":"","facts":{"system":"Windows 11","computer":"PC","processor":"x","memory_bytes":16,"memory_free_bytes":8,"disks":[{"name":"C:","total_bytes":10,"free_bytes":3}],"running_s":60}}"#)
        guard case .answer(let answer)? = facts else { return XCTFail("no answer") }
        XCTAssertEqual(answer.facts?.disks.first?.freeBytes, 3)
        XCTAssertEqual(answer.facts?.runningS, 60)
    }

    func testWritesTheWordsOfTheCore() throws {
        let json = try XCTUnwrap(Assist.host(AssistHost()).json)
        let fields = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
        XCTAssertEqual(Set(fields.keys), ["kind", "can_chat", "can_draw", "can_info", "can_restart", "can_elevate", "is_elevated",
                                          "screens", "screen", "wake_macs"])
        let facts = try XCTUnwrap(Assist.answer(AssistAnswer(what: .info, outcome: .done, facts: AssistFacts(runningS: 5))).json)
        XCTAssertTrue(facts.contains(#""running_s":5"#) && facts.contains(#""memory_free_bytes":0"#), facts)
        XCTAssertNil(Assist.stroke(AssistStroke(id: 1, points: [.nan, 0])).json)
    }

    func testUnknownKindsAreIgnored() {
        for strange in [#"{"kind":"dance"}"#, #"{"kind":"ask","what":"format"}"#, #"{"kind":"screen"}"#, #"{"kind":"screen","id":-1}"#, "{}"] {
            XCTAssertNil(received(strange), strange)
        }
    }

    func testStatusKnowsTheQuestions() {
        let status = HelpStatus(bits: 2 | 4 | 3 << 10 | 1 << 14)
        XCTAssertEqual(status.question, .info)
        XCTAssertFalse(status.infoAllowed)
        XCTAssertTrue(status.elevateAllowed)
        XCTAssertNil(HelpStatus(bits: 2).question)
        XCTAssertEqual(HelpStatus(bits: 2 | 5 << 10).question, .elevate)
        XCTAssertEqual(HelpStatus(bits: 2 | 1 << 10 | 1 << 8).question, .files, "the network does not run into the question")
        XCTAssertTrue(HelpStatus(bits: 2 | 1 << 13).infoAllowed)
        XCTAssertNil(HelpStatus.over.question)
    }

    // MARK: - Chat

    func testChatIsPlainText() {
        XCTAssertEqual(ChatLog.plain(" a\u{7}b\r\nc\u{1B}[31m "), "ab\nc[31m")
        XCTAssertEqual(ChatLog.plain("<b>x</b>"), "<b>x</b>")
        XCTAssertNil(ChatLog.plain(" \n\t "))
        XCTAssertEqual(ChatLog.plain(String(repeating: "x", count: 5000))?.count, 2000)
        let family = "👨‍👩‍👧"
        let cut = ChatLog.plain(String(repeating: family, count: 500)) ?? ""
        XCTAssertLessThanOrEqual(cut.unicodeScalars.count, 2000)
        XCTAssertTrue(cut.hasSuffix(family), "no half letters")
    }

    func testChatCountsWhatNobodyHasSeen() {
        var chat = ChatLog()
        XCTAssertTrue(chat.receive("eins"))
        XCTAssertTrue(chat.receive("zwei"))
        XCTAssertFalse(chat.receive("\u{0}"))
        XCTAssertEqual(chat.unread, 2)
        chat.isOpen = true
        XCTAssertEqual(chat.unread, 0)
        chat.receive("drei")
        XCTAssertEqual(chat.unread, 0)
        XCTAssertEqual(chat.write(" vier "), "vier")
        XCTAssertEqual(chat.entries.map(\.isOwn), [false, false, false, true])
        for _ in 0..<400 { chat.receive("x") }
        XCTAssertEqual(chat.entries.count, ChatLog.mostEntries)
        XCTAssertEqual(Set(chat.entries.map(\.id)).count, ChatLog.mostEntries)
    }

    // MARK: - Screens

    private func screen(_ id: UInt32, isMain: Bool = false) -> AssistScreen { AssistScreen(id: id, name: "", width: 10, height: 10, isMain: isMain) }

    func testChoiceOfAScreen() {
        var choice = ScreenChoice()
        XCTAssertEqual(choice.shown, 0)
        XCTAssertTrue(choice.update([screen(5), screen(6, isMain: true)]))
        XCTAssertFalse(choice.update([screen(5), screen(6, isMain: true)]))
        XCTAssertEqual(choice.shown, 6)
        choice.recorded = 6
        XCTAssertFalse(choice.want(9))
        XCTAssertEqual(choice.shown, 6)
        XCTAssertTrue(choice.want(5))
        XCTAssertEqual(choice.shown, 5, "the wish counts before the recording has changed")
        choice.recorded = 5
        XCTAssertTrue(choice.update([screen(6, isMain: true)]))
        XCTAssertEqual(choice.shown, 6, "unplugged: back to the main one")
    }

    func testMouseStaysOnTheShownScreen() {
        let left = CGRect(x: -1920, y: 100, width: 1920, height: 1080)
        XCTAssertEqual(ScreenPlace.global(x: 10, y: 20, in: left), CGPoint(x: -1910, y: 120))
        XCTAssertEqual(ScreenPlace.global(x: 99_999, y: -5, in: left), CGPoint(x: -1, y: 100))
        XCTAssertNil(ScreenPlace.global(x: .nan, y: 0, in: left))
        XCTAssertNil(ScreenPlace.global(x: 1, y: 1, in: .zero), "a screen that is gone has no size")
    }

    // MARK: - Drawing

    func testLinesGrowAndFade() {
        var board = StrokeBoard()
        board.receive(AssistStroke(id: 1, points: [0, 0, 0.5, 0.5]), at: 0)
        board.receive(AssistStroke(id: 1, points: [1, 1]), at: 1)
        XCTAssertEqual(board.lines(at: 20).first?.points.count, 3, "it stays while it is being drawn")
        board.receive(AssistStroke(id: 1, isDone: true), at: 20)
        XCTAssertEqual(board.lines(at: 25.9).first?.opacity, 1)
        XCTAssertEqual(board.lines(at: 26.25).first?.opacity ?? 0, 0.5, accuracy: 0.01)
        XCTAssertTrue(board.lines(at: 26.6).isEmpty)
        XCTAssertTrue(board.isEmpty)
    }

    func testALineWithoutAnEndGoesAway() {
        var board = StrokeBoard()
        board.receive(AssistStroke(id: 1, points: [0, 0]), at: 0)
        XCTAssertTrue(board.lines(at: 31).isEmpty)
    }

    func testBoardHasLimits() {
        var board = StrokeBoard()
        for id in 0..<300 { board.receive(AssistStroke(id: UInt32(id), points: [0.1, 0.1]), at: 0) }
        XCTAssertEqual(board.lines(at: 0).count, StrokeBoard.mostStrokes)
        board.receive(.clear, at: 0)
        XCTAssertTrue(board.isEmpty)
        for _ in 0..<30 { board.receive(AssistStroke(id: 1, points: Array(repeating: 0.5, count: 9000)), at: 0) }
        XCTAssertEqual(board.lines(at: 0).first?.points.count, StrokeBoard.mostPoints)
    }

    func testStrangePointsAreLeftOut() {
        var board = StrokeBoard()
        board.receive(AssistStroke(id: 1, points: [0.5]), at: 0)
        board.receive(AssistStroke(id: 2, points: [.infinity, 0]), at: 0)
        XCTAssertTrue(board.isEmpty)
        board.receive(AssistStroke(id: 3, points: [-4, 9]), at: 0)
        XCTAssertEqual(board.lines(at: 0).first?.points, [CGPoint(x: 0, y: 1)])
    }

    func testAFinishedLineIsNotContinued() {
        var board = StrokeBoard()
        board.receive(AssistStroke(id: 1, points: [0, 0], isDone: true), at: 0)
        board.receive(AssistStroke(id: 1, points: [1, 1]), at: 1)
        XCTAssertEqual(board.lines(at: 1).count, 2)
    }
}
