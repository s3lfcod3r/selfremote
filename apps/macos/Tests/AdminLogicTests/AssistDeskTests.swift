import AdminLogic
import CoreGraphics
import Foundation
import HelpLogic
import XCTest

final class AssistDeskTests: XCTestCase {
    private func offer(_ change: (inout AssistHost) -> Void = { _ in }) -> Assist {
        var host = AssistHost()
        (host.canInfo, host.canRestart, host.canElevate) = (true, true, true)
        change(&host)
        return .host(host)
    }

    private func answer(_ what: AssistWhat, _ outcome: AssistOutcome, number: String = "", facts: AssistFacts? = nil) -> Assist {
        .answer(AssistAnswer(what: what, outcome: outcome, number: number, facts: facts))
    }

    func testAnOldProgramOffersNothing() {
        let desk = AssistDesk()
        for what in [AssistWhat.info, .restart, .elevate] { XCTAssertFalse(desk.canAsk(what, hasControl: true)) }
        XCTAssertFalse(desk.hasChoice)
    }

    func testWatchingIsEnoughForTheFacts() {
        var desk = AssistDesk()
        _ = desk.receive(offer(), at: 0)
        XCTAssertTrue(desk.canAsk(.info, hasControl: false))
        XCTAssertFalse(desk.canAsk(.restart, hasControl: false))
        XCTAssertTrue(desk.canAsk(.elevate, hasControl: true))
        _ = desk.receive(offer { $0.isElevated = true }, at: 0)
        XCTAssertFalse(desk.canAsk(.elevate, hasControl: true))
    }

    func testFactsAfterAYes() {
        var desk = AssistDesk()
        _ = desk.receive(offer(), at: 0)
        desk.ask(.info, at: 0)
        XCTAssertFalse(desk.canAsk(.restart, hasControl: true), "one question at a time")
        XCTAssertEqual(desk.receive(answer(.info, .waiting), at: 1), .answered(AskNote(what: .info, state: .waiting)))
        _ = desk.receive(answer(.info, .done, facts: AssistFacts(system: "x")), at: 2)
        XCTAssertEqual(desk.facts?.system, "x")
        desk.ask(.info, at: 3)
        _ = desk.receive(answer(.info, .done), at: 4)
        XCTAssertEqual(desk.note?.state, .failed, "done without facts is nothing")
    }

    func testOnlyAnswersToOwnQuestionsCount() {
        var desk = AssistDesk()
        _ = desk.receive(offer(), at: 0)
        XCTAssertNil(desk.receive(answer(.restart, .done, number: "123456789"), at: 0))
        desk.ask(.info, at: 0)
        XCTAssertNil(desk.receive(answer(.restart, .done, number: "123456789"), at: 0))
        XCTAssertNil(desk.receive(.ask(.info), at: 0))
        XCTAssertNil(desk.receive(.screen(1), at: 0))
        XCTAssertEqual(desk.note, AskNote(what: .info, state: .sent))
    }

    func testRestartBringsANumber() {
        var desk = AssistDesk()
        _ = desk.receive(offer(), at: 0)
        desk.ask(.restart, at: 0)
        XCTAssertEqual(desk.comeBackNumber, "")
        XCTAssertEqual(desk.receive(answer(.restart, .done, number: "123456789"), at: 1), .answered(AskNote(what: .restart, state: .done)))
        XCTAssertEqual(desk.comeBackNumber, "123456789")
        desk.tick(at: 200)
        XCTAssertEqual(desk.note?.state, .done, "it stays to be read while the computer goes down")
        XCTAssertFalse(desk.canAsk(.info, hasControl: true))
        desk.tick(at: 301)
        XCTAssertEqual(desk.comeBackNumber, "", "it is still here, so it does not restart any more")
        desk.ask(.restart, at: 302)
        _ = desk.receive(answer(.restart, .done, number: "12"), at: 303)
        XCTAssertEqual(desk.comeBackNumber, "")
    }

    func testARestartCanBeCalledOffLater() {
        var desk = AssistDesk()
        _ = desk.receive(offer(), at: 0)
        XCTAssertNil(desk.receive(answer(.restart, .failed), at: 0), "nothing was going on")
        desk.ask(.restart, at: 0)
        _ = desk.receive(answer(.restart, .done, number: "123456789"), at: 1)
        XCTAssertEqual(desk.receive(answer(.restart, .failed), at: 170), .answered(AskNote(what: .restart, state: .failed)))
        XCTAssertEqual(desk.comeBackNumber, "")
        desk.tick(at: 177)
        XCTAssertEqual(desk.note?.state, .failed)
        desk.tick(at: 178)
        XCTAssertNil(desk.note)
        XCTAssertTrue(desk.canAsk(.restart, hasControl: true))
    }

    func testQuestionsAndNotesEnd() {
        var desk = AssistDesk()
        desk.ask(.info, at: 0)
        desk.tick(at: 14)
        XCTAssertEqual(desk.note?.state, .sent)
        desk.tick(at: 15)
        XCTAssertEqual(desk.note?.state, .failed)
        desk.ask(.elevate, at: 20)
        _ = desk.receive(answer(.elevate, .waiting), at: 20)
        desk.tick(at: 149)
        XCTAssertEqual(desk.note?.state, .waiting)
        desk.tick(at: 150)
        XCTAssertEqual(desk.note?.state, .noReply)
        desk.tick(at: 158)
        XCTAssertNil(desk.note)
    }

    // MARK: - Coming back after a restart

    func testCallsUntilThePersonAnswers() throws {
        var plan = try XCTUnwrap(ComeBack(number: "123 456 789", at: 100))
        XCTAssertEqual(plan.number, "123456789")
        for second in 0..<20 {
            let pause = try XCTUnwrap(plan.pause(after: second % 2 == 0 ? .unknownNumber : .unreachable, at: 100 + Double(second)))
            XCTAssertTrue((5...8).contains(pause))
        }
        XCTAssertGreaterThan(try XCTUnwrap(plan.pause(after: .tooOften, at: 200)), 8)
        for final in [Refusal.declined, .noReply, .busy] { XCTAssertNil(plan.pause(after: final, at: 200)) }
        XCTAssertNotNil(plan.pause(after: .unreachable, at: 999))
        XCTAssertNil(plan.pause(after: .unreachable, at: 1000), "a quarter of an hour is enough")
        XCTAssertNil(ComeBack(number: "12", at: 0))
    }

    // MARK: - Waking up

    func testNetworkCards() {
        XCTAssertEqual(WakeAddress.normal(" AA-BB-CC-DD-EE-0F "), "aa:bb:cc:dd:ee:0f")
        XCTAssertEqual(WakeAddress.normal("aabb.ccdd.ee0f"), "aa:bb:cc:dd:ee:0f")
        for bad in ["", "aa:bb", "00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff", "aa:bb:cc:dd:ee:0f:11", "aa:bb:cc:dd:ee:0f;reboot", "٣a:bb:cc:dd:ee:0f"] {
            XCTAssertNil(WakeAddress.normal(bad), bad)
        }
        let many = (0..<9).map { "0a:00:00:00:00:0\($0)" }
        XCTAssertEqual(WakeAddress.cleaned(["x", many[0]] + many), Array(many.prefix(4)))
    }

    func testBookKeepsNetworkCards() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("book-\(UUID().uuidString).json")
        defer { try? FileManager.default.removeItem(at: file) }
        // A file of an older version.
        try Data(#"[{"id":"a","name":"PC","number":"123456789"}]"#.utf8).write(to: file)
        let old = try XCTUnwrap(DeviceBook.read(file))
        XCTAssertEqual(old.devices.first?.wakeAddresses, [])
        let book = try XCTUnwrap(old.remembering(wakeMacs: ["AA-BB-CC-DD-EE-0F", "no"], of: "123 456 789"))
        try book.write(file)
        XCTAssertEqual(DeviceBook.read(file)?.devices.first?.wakeAddresses, ["aa:bb:cc:dd:ee:0f"])
        XCTAssertNil(book.remembering(wakeMacs: ["aa:bb:cc:dd:ee:0f"], of: "123456789"), "nothing new")
        XCTAssertNil(book.remembering(wakeMacs: [], of: "123456789"), "a line without them does not delete them")
        XCTAssertNil(book.remembering(wakeMacs: ["aa:bb:cc:dd:ee:0e"], of: "987654321"), "only saved computers")
        XCTAssertEqual(book.saving(name: "Neu", number: "123456789")?.devices.first?.wakeAddresses, ["aa:bb:cc:dd:ee:0f"])
        try Data(#"[{"id":"a","name":"PC","number":"123456789","wakeMacs":["; rm"]}]"#.utf8).write(to: file)
        XCTAssertEqual(DeviceBook.read(file)?.devices.first?.wakeAddresses, [])
    }

    // MARK: - Drawing

    func testPenSendsOnlyWhatIsNew() {
        var pen = StrokePen()
        XCTAssertTrue(pen.release().isEmpty)
        pen.press(CGPoint(x: 0.5, y: 0.5))
        XCTAssertFalse(pen.move(CGPoint(x: 0.5001, y: 0.5)))
        XCTAssertTrue(pen.move(CGPoint(x: 0.75, y: 0.5)))
        XCTAssertEqual(pen.take(), [AssistStroke(id: 1, points: [0.5, 0.5, 0.75, 0.5])])
        XCTAssertTrue(pen.take().isEmpty)
        pen.move(CGPoint(x: 1, y: 1))
        XCTAssertEqual(pen.release(), [AssistStroke(id: 1, points: [1, 1], isDone: true)])
        XCTAssertFalse(pen.move(CGPoint(x: 0, y: 0)))
        pen.press(.zero)
        XCTAssertEqual(pen.release(), [AssistStroke(id: 2, points: [0, 0], isDone: true)], "a click is one point")
    }

    func testPenCutsLongLines() {
        var pen = StrokePen()
        pen.press(.zero)
        for step in 1...6000 { pen.move(CGPoint(x: step % 2 == 0 ? 0 : 1, y: 0)) }
        let pieces = pen.release()
        XCTAssertTrue(pieces.allSatisfy { $0.points.count <= 512 && $0.points.count % 2 == 0 })
        XCTAssertEqual(pieces.reduce(0) { $0 + $1.points.count / 2 }, StrokeBoard.mostPoints)
        XCTAssertEqual(pieces.filter(\.isDone).count, 1)
        XCTAssertTrue(pieces.last?.isDone ?? false)
    }

    func testPartOfThePicture() {
        let place = PicturePlace(view: CGSize(width: 200, height: 400), picture: CGSize(width: 100, height: 100), screen: .zero)
        XCTAssertEqual(place.part(CGPoint(x: 100, y: 150)), CGPoint(x: 0.5, y: 0.25))
        XCTAssertEqual(place.part(CGPoint(x: -5, y: 1000)), CGPoint(x: 0, y: 1))
        XCTAssertNil(place.remote(.zero), "the size of the other screen is not known yet")
    }

    // MARK: - Small things

    func testFacts() {
        XCTAssertEqual(Facts.running(93_784), Facts.Running(days: 1, hours: 2, minutes: 3))
        XCTAssertEqual(Facts.running(.max).minutes, Facts.running(.max).minutes)
        XCTAssertTrue(Facts.isPlausible(free: 1, of: 2))
        XCTAssertFalse(Facts.isPlausible(free: 3, of: 2))
        XCTAssertFalse(Facts.isPlausible(free: 0, of: 0))
    }

    func testNameOfAPicture() {
        XCTAssertEqual(PictureFile.name(at: Date(timeIntervalSince1970: 1_798_732_862), TimeZone(secondsFromGMT: 3600)!),
                       "SelfRemote-2026-12-31-170102.png")
    }
}
