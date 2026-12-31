import CoreVideo
@testable import HelpMedia
import XCTest

final class EncoderTests: XCTestCase {
    private final class Box: @unchecked Sendable {
        private let lock = NSLock()
        private var list: [VideoEncoder.Picture] = []
        func add(_ picture: VideoEncoder.Picture) { lock.withLock { list.append(picture) } }
        var pictures: [VideoEncoder.Picture] { lock.withLock { list } }
    }

    private func picture(_ shade: Int32) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        let options = [kCVPixelBufferIOSurfacePropertiesKey: [String: Any]()] as CFDictionary
        CVPixelBufferCreate(kCFAllocatorDefault, 640, 400, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, options, &made)
        let buffer = try XCTUnwrap(made)
        CVPixelBufferLockBaseAddress(buffer, [])
        defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
        for plane in 0..<2 {
            let size = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane) * CVPixelBufferGetHeightOfPlane(buffer, plane)
            memset(CVPixelBufferGetBaseAddressOfPlane(buffer, plane), plane == 0 ? shade : 128, size)
        }
        return buffer
    }

    /// The first picture has to stand for itself, and the bit rate changes without a new start.
    func testPicturesForABrowser() throws {
        let encoder = try XCTUnwrap(VideoEncoder(width: 640, height: 400, isHevc: false))
        encoder.setRate(bitrate: 2_000_000, peakBytesPerSecond: 400_000, fps: 30)
        let box = Box()
        for index in 0..<6 {
            if index == 3 { encoder.setRate(bitrate: 500_000, peakBytesPerSecond: 100_000, fps: 30) }
            let isAccepted = encoder.encode(try picture(Int32(40 + index * 20)), timeUs: UInt64(index) * 33_333, asKey: index == 5) { made in
                if let made { box.add(made) }
            }
            XCTAssertTrue(isAccepted)
        }
        encoder.finish()

        let made = box.pictures
        XCTAssertGreaterThan(made.count, 3)
        XCTAssertEqual(made.filter(\.isKey).count, 2, "only the first one and the one that was asked for")
        XCTAssertEqual(made.last?.isKey, true)
        let first = try XCTUnwrap(made.first).data
        XCTAssertEqual(Array(first.prefix(4)), [0, 0, 0, 1])
        XCTAssertEqual(first[4] & 0x1F, 7, "starts with the parameters")
    }

    func testSound() throws {
        let encoder = try XCTUnwrap(SoundEncoder())
        encoder.setBitrate(128_000)
        let tone = (0..<9600).map { Float(sin(Double($0) * 440 * 2 * .pi / 48_000)) * 0.5 }
        let packets = encoder.take(left: tone, right: tone)
        XCTAssertGreaterThan(packets.count, 4)
        XCTAssertTrue(packets.allSatisfy { !$0.isEmpty && $0.count < 65_000 })

        let quiet = [Float](repeating: 0, count: 1024)
        for _ in 0..<12 { _ = encoder.take(left: quiet, right: quiet) }
        XCTAssertTrue(encoder.take(left: quiet, right: quiet).isEmpty, "nothing to hear needs no line")
    }
}
