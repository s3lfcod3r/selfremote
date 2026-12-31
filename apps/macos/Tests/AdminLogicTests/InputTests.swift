@testable import AdminLogic
import CoreGraphics
import XCTest

final class InputTests: XCTestCase {
    private func action(_ key: UInt16, _ letter: String, _ held: KeyPlan.Modifiers = [], _ system: RemoteSystem = .windows) -> KeyPlan.Action {
        KeyPlan.action(key: key, letter: letter, held: held, system: system)
    }

    func testLettersAreText() {
        XCTAssertEqual(action(0, "a"), .text)
        XCTAssertEqual(action(41, "ö", .shift), .text)
        XCTAssertEqual(action(37, "l", .option), .text, "the at sign on a German keyboard")
    }

    func testShortcuts() {
        XCTAssertEqual(action(8, "c", .command), .stroke(.init(key: 8, modifiers: .control)))
        XCTAssertEqual(action(8, "c", .command, .mac), .stroke(.init(key: 8, modifiers: .command)))
        XCTAssertEqual(action(9, "v", .command), .paste(.init(key: 9, modifiers: .control)))
        // Y and Z are swapped on a German keyboard: the letter counts.
        XCTAssertEqual(action(16, "z", .command), .stroke(.init(key: 6, modifiers: .control)))
        XCTAssertEqual(action(123, "", .command), .stroke(.init(key: 115)))
        XCTAssertEqual(action(124, "", [.command, .shift]), .stroke(.init(key: 119, modifiers: .shift)))
        XCTAssertEqual(action(123, "", .option), .stroke(.init(key: 123, modifiers: .control)))
        XCTAssertEqual(action(123, "", .option, .mac), .stroke(.init(key: 123, modifiers: .option)))
        XCTAssertEqual(action(76, ""), .stroke(.init(key: 36)))
        XCTAssertEqual(KeyPlan.special(.closeWindow), .init(key: 118, modifiers: .option))
    }

    func testScrolling() {
        XCTAssertEqual(ScrollPlan.move(dx: 0, dy: 0.1, isPrecise: false, system: .windows).dy, 3)
        XCTAssertEqual(ScrollPlan.move(dx: 0, dy: -40, isPrecise: false, system: .windows).dy, -15)
        XCTAssertEqual(ScrollPlan.move(dx: 7, dy: 7, isPrecise: true, system: .android).dx, 7)
        XCTAssertEqual(ScrollPlan.move(dx: 7, dy: 7, isPrecise: true, system: .windows).dx, 2, accuracy: 0.001)
        XCTAssertEqual(ScrollPlan.move(dx: .nan, dy: 1, isPrecise: true, system: .windows).dy, 0)
    }

    func testPlaceOfThePicture() throws {
        let place = PicturePlace(view: CGSize(width: 1000, height: 1000), picture: CGSize(width: 2000, height: 1000),
                                 screen: CGSize(width: 1000, height: 500))
        XCTAssertEqual(place.frame, CGRect(x: 0, y: 250, width: 1000, height: 500))
        XCTAssertEqual(place.remote(CGPoint(x: 500, y: 500)), CGPoint(x: 500, y: 250))
        XCTAssertEqual(place.remote(CGPoint(x: -5, y: 0)), CGPoint(x: 0, y: 0), "beside the picture it is the edge")
        XCTAssertNil(PicturePlace(view: .zero, picture: .zero, screen: .zero).remote(.zero))
    }

    func testPictureParts() {
        let packet = Data([0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 0x88, 9, 0, 0, 1, 0x65, 0x08, 9, 0, 0, 0, 1, 0x41, 0x9A])
        let parts = PictureParts(packet, isHevc: false)
        XCTAssertEqual(parts.settings, [Data([0x67, 1, 2]), Data([0x68, 3])])
        XCTAssertEqual(parts.pictures.map(\.isKey), [true, false])
        XCTAssertEqual(parts.pictures.first?.ranges.count, 2, "two parts of one picture")
        XCTAssertEqual(parts.pictures.first?.packedLength, 14)
        for broken in [Data(), Data([0, 0, 1]), Data([0, 0, 0, 1]), Data([1, 2, 3])] {
            XCTAssertTrue(PictureParts(broken, isHevc: true).pictures.isEmpty)
        }
    }

    func testCounter() {
        var counter = PictureCounter()
        for index in 0..<60 { counter.add(bytes: 1000, at: 10 + Double(index) / 60) }
        let numbers = counter.numbers(at: 10.99)
        XCTAssertEqual(numbers.fps, 60)
        XCTAssertEqual(numbers.kbps, 480)
        XCTAssertEqual(counter.numbers(at: 20).fps, 0)
    }

    func testPace() {
        var pace = PicturePace()
        let first = pace.plan(now: 1, isKey: true).at
        XCTAssertEqual(first, 1.002, accuracy: 0.0001)
        var last = first
        // Ten pictures at once: one after the other, but never far behind.
        for _ in 0..<10 {
            let plan = pace.plan(now: 1, isKey: false)
            XCTAssertGreaterThanOrEqual(plan.at, last)
            XCTAssertLessThanOrEqual(plan.at, 1.0381)
            last = plan.at
        }
        XCTAssertTrue(pace.plan(now: 1, isKey: true).dropsWaiting)
        XCTAssertEqual(pace.plan(now: 5, isKey: false).at, 5.002, accuracy: 0.0001)
    }
}
