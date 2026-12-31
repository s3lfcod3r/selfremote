import AVFoundation
import CoreMedia
import Foundation

/// Packs the sound of the computer as AAC-LC, 48 kHz stereo. Use it on one queue.
public final class SoundEncoder {
    public static let sampleRate = 48_000
    public static let channels = 2
    private static let packetFrames = 1024
    private static let silence: Float = 1.5e-5
    private static let quietPacketsSent = 8
    private static let mostWaiting = packetFrames * 16

    /// Gets the code of the system when a piece of sound could not be packed.
    public var onProblem: (Int) -> Void = { _ in }

    private let plain: AVAudioFormat
    private let packed: AVAudioFormat
    private let converter: AVAudioConverter
    private var left: [Float] = []
    private var right: [Float] = []
    private var quietPackets = 0

    public init?() {
        var description = AudioStreamBasicDescription(
            mSampleRate: Double(Self.sampleRate),
            mFormatID: kAudioFormatMPEG4AAC,
            mFormatFlags: UInt32(MPEG4ObjectID.AAC_LC.rawValue),
            mBytesPerPacket: 0,
            mFramesPerPacket: UInt32(Self.packetFrames),
            mBytesPerFrame: 0,
            mChannelsPerFrame: UInt32(Self.channels),
            mBitsPerChannel: 0,
            mReserved: 0
        )
        guard let plain = AVAudioFormat(standardFormatWithSampleRate: Double(Self.sampleRate), channels: AVAudioChannelCount(Self.channels)),
              let packed = AVAudioFormat(streamDescription: &description),
              let converter = AVAudioConverter(from: plain, to: packed) else { return nil }
        self.plain = plain
        self.packed = packed
        self.converter = converter
    }

    public func setBitrate(_ bitrate: Int) {
        if converter.bitRate != bitrate { converter.bitRate = bitrate }
    }

    /// Finished packets for a piece of sound out of the screen recording.
    public func take(_ sample: CMSampleBuffer) -> [Data] {
        guard let format = CMSampleBufferGetFormatDescription(sample),
              let kind = CMAudioFormatDescriptionGetStreamBasicDescription(format)?.pointee,
              kind.mFormatFlags & kAudioFormatFlagIsFloat != 0, kind.mBitsPerChannel == 32,
              Int(kind.mSampleRate) == Self.sampleRate else { return [] }
        let read: ([Float], [Float])? = try? sample.withAudioBufferList { list, _ in
            Self.split(list)
        }
        guard let (newLeft, newRight) = read else { return [] }
        return take(left: newLeft, right: newRight)
    }

    public func take(left newLeft: [Float], right newRight: [Float]) -> [Data] {
        guard newLeft.count == newRight.count else { return [] }
        left += newLeft
        right += newRight
        if left.count > Self.mostWaiting {
            left.removeFirst(left.count - Self.packetFrames)
            right.removeFirst(right.count - Self.packetFrames)
        }
        var packets: [Data] = []
        while left.count >= Self.packetFrames {
            if let packet = nextPacket() { packets.append(packet) }
            left.removeFirst(Self.packetFrames)
            right.removeFirst(Self.packetFrames)
        }
        return packets
    }

    private func nextPacket() -> Data? {
        let isQuiet = !(0..<Self.packetFrames).contains { abs(left[$0]) > Self.silence || abs(right[$0]) > Self.silence }
        quietPackets = isQuiet ? quietPackets + 1 : 0
        // Nothing to hear needs no line.
        guard quietPackets <= Self.quietPacketsSent else { return nil }

        guard let input = AVAudioPCMBuffer(pcmFormat: plain, frameCapacity: AVAudioFrameCount(Self.packetFrames)),
              let samples = input.floatChannelData else { return nil }
        input.frameLength = AVAudioFrameCount(Self.packetFrames)
        for index in 0..<Self.packetFrames {
            samples[0][index] = max(-1, min(1, left[index]))
            samples[1][index] = max(-1, min(1, right[index]))
        }

        let output = AVAudioCompressedBuffer(format: packed, packetCapacity: 1,
                                             maximumPacketSize: max(converter.maximumOutputPacketSize, 2048))
        var isTaken = false
        var problem: NSError?
        _ = converter.convert(to: output, error: &problem) { _, status in
            if isTaken {
                status.pointee = .noDataNow
                return nil
            }
            isTaken = true
            status.pointee = .haveData
            return input
        }
        if let problem { onProblem(problem.code) }
        guard problem == nil, output.packetCount > 0 else { return nil }
        let place = output.packetDescriptions?.pointee
        let start = Int(place?.mStartOffset ?? 0)
        let length = Int(place?.mDataByteSize ?? output.byteLength)
        guard length > 0 else { return nil }
        return Data(bytes: output.data.advanced(by: start), count: length)
    }

    /// Both channels, whether they lie one after the other or mixed.
    private static func split(_ list: UnsafeMutableAudioBufferListPointer) -> ([Float], [Float])? {
        let parts = list.map { part in
            Array(UnsafeRawBufferPointer(start: part.mData, count: Int(part.mDataByteSize)).bindMemory(to: Float.self))
        }
        if parts.count >= 2 { return parts[0].count == parts[1].count ? (parts[0], parts[1]) : nil }
        guard let mixed = parts.first, let count = list.first.map({ Int($0.mNumberChannels) }), count > 0 else { return nil }
        if count == 1 { return (mixed, mixed) }
        let frames = mixed.count / count
        return ((0..<frames).map { mixed[$0 * count] }, (0..<frames).map { mixed[$0 * count + 1] })
    }
}
