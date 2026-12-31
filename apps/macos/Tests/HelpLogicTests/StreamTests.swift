import HelpLogic
import XCTest

final class StreamTests: XCTestCase {
    private func event(_ json: String) -> ControlEvent { ControlEvent.decode(Data(json.utf8))! }

    private func plan(_ change: (inout StreamConditions) -> Void) -> StreamPlan {
        var now = StreamConditions()
        change(&now)
        return StreamPolicy.plan(screenWidth: 3456, screenHeight: 2234, now)
    }

    func testHomeNetworkGetsSixtyPictures() {
        let home = plan { _ in }
        XCTAssertEqual(home.fps, 60)
        XCTAssertEqual(home.width, 3200)
        XCTAssertEqual(home.bitrate, 16_000_000)
        XCTAssertFalse(home.isHevc)
    }

    func testSmallScreensAreNotBlownUp() {
        let small = StreamPolicy.plan(screenWidth: 1441, screenHeight: 901, StreamConditions())
        XCTAssertEqual([small.width, small.height], [1440, 900])
    }

    func testViewerAndRelayLimitTogether() {
        let budget = event(#"{"type":"relay_budget","max_long_edge":1280,"max_fps":24,"max_bitrate_kbps":900}"#)
        let limited = plan {
            $0.tier = .relay
            $0.budget = RelayBudget(event: budget)
            $0.quality.maxFps = 60
        }
        XCTAssertEqual(limited.width, 1280)
        XCTAssertEqual(limited.fps, 24)
        XCTAssertEqual(limited.bitrate, 900_000)
        XCTAssertLessThanOrEqual(limited.peakBytesPerSecond, 112_500)
        // The same numbers mean nothing at home.
        XCTAssertEqual(plan { $0.budget = RelayBudget(event: budget) }.fps, 60)
    }

    func testZerosTakeTheBudgetAway() {
        XCTAssertNil(RelayBudget(event: event(#"{"type":"relay_budget","max_long_edge":0,"max_fps":0,"max_bitrate_kbps":0}"#)))
    }

    func testBadLinesGetLess() {
        let good = plan { $0.tier = .direct }
        let bad = plan { $0.tier = .direct; $0.rttMs = 200; $0.congestion = 2 }
        XCTAssertLessThan(bad.width, good.width)
        XCTAssertLessThan(bad.fps, good.fps)
        XCTAssertLessThan(bad.bitrate, good.bitrate)
    }

    func testQualityOfTheBrowser() {
        let quality = ClientQuality(event: event(
            #"{"type":"stream_quality","quality_mode":3,"max_long_edge":1280,"max_fps":30,"max_bitrate_kbps":1500,"prefer_hevc":true,"hevc_unsupported":true}"#))
        XCTAssertFalse(quality.wantsHevc)
        let saving = plan { $0.quality = quality }
        XCTAssertEqual([saving.width, saving.fps, saving.bitrate], [1280, 30, 826_000])
    }

    func testChangesAreMergedAndNeverPostponed() {
        var planned: [(TimeInterval, () -> Void)] = []
        var applied = 0
        let merger = ChangeMerger(delay: 0.2, schedule: { planned.append(($0, $1)) }, apply: { applied += 1 })
        for _ in 0..<20 { merger.note() }
        XCTAssertEqual(planned.count, 1)
        XCTAssertEqual(planned[0].0, 0.2)
        XCTAssertEqual(applied, 0)
        planned[0].1()
        XCTAssertEqual(applied, 1)
        merger.note()
        XCTAssertEqual(planned.count, 2)
    }

    func testStatusBits() {
        let status = HelpStatus(bits: 7 << 32 | 1 << 8 | 32 | 4 | 2)
        XCTAssertEqual(status.phase, .running)
        XCTAssertEqual(status.network, .reachable)
        XCTAssertEqual(status.requestId, 7)
        XCTAssertTrue(status.interrupted && status.allowsInput)
        // Asking is not running, whatever the other bits say.
        XCTAssertFalse(HelpStatus(bits: 4 | 1).allowsInput)
        XCTAssertFalse(HelpStatus(bits: 2).allowsInput)
        XCTAssertEqual(HelpStatus.over.phase, .over)
    }

    func testStartMarksReplaceLengths() {
        let picture: [UInt8] = [0, 0, 0, 2, 0x65, 1, 0, 0, 0, 1, 0x41]
        let sets = [Data([0x67, 9])]
        let made = picture.withUnsafeBytes { AnnexB.convert($0, lengthBytes: 4, parameterSets: sets) }
        XCTAssertEqual(made, Data([0, 0, 0, 1, 0x67, 9, 0, 0, 0, 1, 0x65, 1, 0, 0, 0, 1, 0x41]))
        for broken: [UInt8] in [[0, 0, 0, 3, 1], [0, 0], [0, 0, 0, 0]] {
            XCTAssertNil(broken.withUnsafeBytes { AnnexB.convert($0, lengthBytes: 4, parameterSets: []) })
        }
    }
}
