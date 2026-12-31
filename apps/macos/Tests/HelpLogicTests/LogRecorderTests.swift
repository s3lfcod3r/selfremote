import Foundation
import XCTest
@testable import HelpLogic

final class LogRecorderTests: XCTestCase {
    private let zone = TimeZone(secondsFromGMT: 3600)!
    private let system = OperatingSystemVersion(majorVersion: 15, minorVersion: 8, patchVersion: 3)

    private final class Clock: @unchecked Sendable {
        var now = Date(timeIntervalSince1970: 1_798_732_862.123)
    }

    private func body(_ text: String) -> [String] {
        text.components(separatedBy: "---\n").last!.split(separator: "\n").map(String.init)
    }

    func testFormat() {
        let clock = Clock()
        let log = LogRecorder(zone: zone, clock: { clock.now })
        log.note(.start)
        log.note(.server(.reachable))
        log.note(.answered(.control))
        log.note(.way(.direct))
        log.note(.picture(fps: 60, width: 1920, height: 1080, kbps: 8000, rtt: 5))
        log.note(.problem(.encoder, code: -12903))
        log.note(.ended(.helper))
        let lines = log.text(LogHeader(version: "1.4.0", system: system, isGerman: true)).components(separatedBy: "\n")
        XCTAssertEqual(Array(lines[0...1]), ["SelfRemote log 1", "program: help-mac 1.4.0"])
        XCTAssertTrue(lines[2].hasPrefix("system: macOS 15.8.3 "))
        XCTAssertEqual(lines[3], "language: de")
        XCTAssertNotNil(lines[4].range(of: #"^saved: \d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\+01:00$"#, options: .regularExpression), lines[4])
        XCTAssertEqual(lines[5], "---")
        XCTAssertNotNil(lines[6].range(of: #"^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d{3} start$"#, options: .regularExpression), lines[6])
        XCTAssertEqual(lines[7...12].map { String($0.dropFirst(24)) }, [
            "server reachable", "answered control", "way direct", "picture fps=60 size=1920x1080 kbps=8000 rtt=5",
            "problem encoder code=-12903", "ended by=helper",
        ])
        XCTAssertNotNil(log.fileName().range(of: #"^SelfRemote-Protokoll-help-mac-\d{4}-\d\d-\d\d-\d{4}\.txt$"#, options: .regularExpression))
    }

    func testTheAdminProgram() {
        let log = LogRecorder(zone: zone)
        let events: [LogEvent] = [
            .keySaved, .connecting, .asked, .connected, .tool(.files, .asked), .tool(.files, .on), .tool(.terminal, .off),
            .problem(.noAnswer, code: 0), .ended(.lost),
        ]
        events.forEach(log.note)
        let text = log.text(LogHeader(program: "admin-mac", version: "1.4.0", system: system, isGerman: true))
        XCTAssertTrue(text.contains("\nprogram: admin-mac 1.4.0\n"))
        XCTAssertEqual(body(text).map { String($0.dropFirst(24)) }, [
            "key saved", "connecting", "asked", "connected", "files asked", "files on", "terminal off", "problem no-answer code=0",
            "ended by=lost",
        ])
        XCTAssertTrue(log.fileName(program: "admin-mac").hasPrefix("SelfRemote-Protokoll-admin-mac-"))
    }

    func testKeepsTheLastLines() {
        let log = LogRecorder(zone: zone)
        log.note(.start)
        for rtt in 0..<LogRecorder.mostLines { log.note(.picture(fps: 1, width: 2, height: 2, kbps: 1, rtt: rtt)) }
        let lines = body(log.text(LogHeader(version: "1.4.0", system: system, isGerman: false)))
        XCTAssertEqual(lines.count, LogRecorder.mostLines)
        XCTAssertTrue(lines.first!.hasSuffix("rtt=0"))
    }

    func testTheSameProblemIsNotRepeatedWithEveryPicture() {
        let clock = Clock()
        let log = LogRecorder(zone: zone, clock: { clock.now })
        for _ in 0..<100 { log.note(.problem(.encoder, code: -1)) }
        log.note(.problem(.sound, code: -1))
        clock.now += 6
        log.note(.problem(.encoder, code: -1))
        XCTAssertEqual(body(log.text(LogHeader(version: "1", system: system, isGerman: false))).count, 3)
    }

    /// Every place that takes a value from outside gets things that must never be in the file.
    func testNothingPrivateGetsIn() throws {
        let number = 123_456_789
        let texts = ["123456789", "123 456 789", "https://help.example.net", "10.1.2.3", "/Users/person/Letter.txt", "Letter to the bank - Pages"]
        let log = LogRecorder(zone: zone)
        for value in [number, -number, Int.max, Int.min] {
            log.note(.picture(fps: value, width: value, height: value, kbps: value, rtt: value))
            for kind: LogEvent.Problem in [.noServer, .serverRefused, .core, .screenPermission, .accessibility, .captureList,
                                           .captureStart, .captureStopped, .encoder, .sound, .save, .key, .storage, .connect, .noAnswer,
                                           .rateLimit, .decoder] {
                log.note(.problem(kind, code: value))
            }
            log.note(.server(HelpStatus(bits: UInt64(bitPattern: Int64(value))).network))
        }
        var files: [String] = []
        for text in texts {
            let json = try JSONSerialization.data(withJSONObject: ["type": "link_quality", "link_mode": text, "text": text, "bundle_id": text])
            log.note(.way(LinkTier(mode: ControlEvent.decode(json)?.linkMode)))
            files.append(log.text(LogHeader(version: text, system: system, isGerman: true)))
            files.append(log.text(LogHeader(program: text, version: "1.4.0", system: system, isGerman: true)))
            files.append(log.fileName(program: text))
        }
        files.append(log.fileName())
        for file in files {
            for text in texts { XCTAssertFalse(file.contains(text), text) }
        }
    }
}
