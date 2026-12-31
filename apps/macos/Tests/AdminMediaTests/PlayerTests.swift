import AdminLogic
@testable import AdminMedia
import AVFoundation
import CoreVideo
import HelpMedia
import VideoToolbox
import XCTest

/// What the help program packs has to come out again here.
final class PlayerTests: XCTestCase {
    private final class Box<Value>: @unchecked Sendable {
        private let lock = NSLock()
        private var list: [Value] = []
        func add(_ value: Value) { lock.withLock { list.append(value) } }
        var values: [Value] { lock.withLock { list } }
    }

    private func encoded(isHevc: Bool) throws -> [VideoEncoder.Picture] {
        let encoder = try XCTUnwrap(VideoEncoder(width: 640, height: 400, isHevc: isHevc))
        encoder.setRate(bitrate: 2_000_000, peakBytesPerSecond: 400_000, fps: 30)
        let box = Box<VideoEncoder.Picture>()
        for index in 0..<4 {
            var made: CVPixelBuffer?
            let options = [kCVPixelBufferIOSurfacePropertiesKey: [String: Any]()] as CFDictionary
            CVPixelBufferCreate(kCFAllocatorDefault, 640, 400, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, options, &made)
            let buffer = try XCTUnwrap(made)
            CVPixelBufferLockBaseAddress(buffer, [])
            for plane in 0..<2 {
                let size = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane) * CVPixelBufferGetHeightOfPlane(buffer, plane)
                memset(CVPixelBufferGetBaseAddressOfPlane(buffer, plane), plane == 0 ? Int32(60 + index * 40) : 128, size)
            }
            CVPixelBufferUnlockBaseAddress(buffer, [])
            XCTAssertTrue(encoder.encode(buffer, timeUs: UInt64(index) * 33_333, asKey: false) { made in
                if let made { box.add(made) }
            })
        }
        encoder.finish()
        return box.values
    }

    private func decodes(isHevc: Bool) throws {
        let packets = try encoded(isHevc: isHevc)
        let first = try XCTUnwrap(packets.first)
        let format = try XCTUnwrap(PicturePlayer.format(PictureParts(first.data, isHevc: isHevc).settings, isHevc: isHevc))
        let size = CMVideoFormatDescriptionGetDimensions(format)
        XCTAssertEqual([size.width, size.height], [640, 400])

        var session: VTDecompressionSession?
        XCTAssertEqual(VTDecompressionSessionCreate(allocator: nil, formatDescription: format, decoderSpecification: nil,
                                                    imageBufferAttributes: nil, outputCallback: nil, decompressionSessionOut: &session), noErr)
        let decoder = try XCTUnwrap(session)
        let shown = Box<Bool>()
        for packet in packets {
            for picture in PictureParts(packet.data, isHevc: isHevc).pictures {
                let sample = try XCTUnwrap(PicturePlayer.sample(picture, of: packet.data, format, at: 1))
                let status = VTDecompressionSessionDecodeFrame(decoder, sampleBuffer: sample, flags: [], infoFlagsOut: nil) { status, _, image, _, _ in
                    shown.add(status == noErr && image != nil)
                }
                XCTAssertEqual(status, noErr)
            }
        }
        VTDecompressionSessionWaitForAsynchronousFrames(decoder)
        VTDecompressionSessionInvalidate(decoder)
        XCTAssertEqual(shown.values.count, packets.count)
        XCTAssertFalse(shown.values.contains(false))
    }

    func testH264() throws { try decodes(isHevc: false) }

    func testHevc() throws {
        guard VideoEncoder(width: 640, height: 400, isHevc: true) != nil else { throw XCTSkip("no encoder for HEVC here") }
        try decodes(isHevc: true)
    }

    func testSound() throws {
        let encoder = try XCTUnwrap(SoundEncoder())
        encoder.setBitrate(128_000)
        let tone = (0..<9600).map { Float(sin(Double($0) * 440 * 2 * .pi / 48_000)) * 0.5 }
        let plain = try XCTUnwrap(AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 2))
        let decoder = try XCTUnwrap(SoundPlayer.decoder(to: plain))
        var loudest: Float = 0
        for packet in encoder.take(left: tone, right: tone) {
            guard let buffer = SoundPlayer.decode(packet, with: decoder, to: plain), let samples = buffer.floatChannelData else { continue }
            for index in 0..<Int(buffer.frameLength) { loudest = max(loudest, abs(samples[0][index])) }
        }
        XCTAssertEqual(loudest, 0.5, accuracy: 0.1)

        let samples = try XCTUnwrap(SoundPlayer.unpack(Data([0, 0x40, 0, 0xC0, 0]), to: plain))
        XCTAssertEqual(samples.frameLength, 1)
        XCTAssertEqual(samples.floatChannelData?[0][0], 0.5)
        XCTAssertEqual(samples.floatChannelData?[1][0], -0.5)
    }
}
