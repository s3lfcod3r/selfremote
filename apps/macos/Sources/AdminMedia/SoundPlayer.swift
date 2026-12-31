import AVFoundation
import HelpLogic

/// Plays the sound of the other computer: AAC from most programs, plain samples from some.
public final class SoundPlayer: @unchecked Sendable {
    private enum Codec { static let samples: UInt8 = 1, aac: UInt8 = 3 }
    private static let settingsFlag: UInt8 = 2
    // About a fifth of a second. More would run behind the picture.
    private static let mostWaiting = 10
    private static let framesPerPacket: AVAudioFrameCount = 1024
    private static let retryPause = 2.0

    private struct Kind: Equatable {
        var rate: Double
        var channels: AVAudioChannelCount
    }

    private let queue = DispatchQueue(label: "selfremote.sound", qos: .userInteractive)
    private var engine: AVAudioEngine?
    private let node = AVAudioPlayerNode()
    private var kind: Kind?
    private var plain: AVAudioFormat?
    private var decoder: AVAudioConverter?
    private var waiting = 0
    private var round = 0
    private var isOn = true
    private var retryAt = -Double.infinity
    private var observer: NSObjectProtocol?

    public init() {}

    deinit { stopEngine() }

    public func set(_ isOn: Bool) {
        queue.async { [self] in
            self.isOn = isOn
            if !isOn { stopEngine() }
        }
    }

    public func stop() {
        queue.async { [self] in stopEngine() }
    }

    /// Any thread. `data` is a copy that belongs to the player.
    public func play(_ data: Data, codec: UInt8, flags: UInt8, channels: UInt8, rate: UInt32) {
        guard flags & Self.settingsFlag == 0, !data.isEmpty, (8_000...192_000).contains(rate), (1...2).contains(channels) else { return }
        queue.async { [self] in
            guard isOn, prepare(Kind(rate: Double(rate), channels: AVAudioChannelCount(channels))), let plain else { return }
            let buffer = codec == Codec.aac ? decode(data, to: plain) : codec == Codec.samples ? Self.unpack(data, to: plain) : nil
            if let buffer, buffer.frameLength > 0 { schedule(buffer) }
        }
    }

    private func schedule(_ buffer: AVAudioPCMBuffer) {
        if waiting >= Self.mostWaiting { restartNode() }
        waiting += 1
        let round = self.round
        node.scheduleBuffer(buffer, completionCallbackType: .dataConsumed) { [weak self] _ in
            self?.queue.async { [weak self] in
                // Buffers from before a restart do not count any more.
                guard let self, self.round == round else { return }
                self.waiting = max(0, self.waiting - 1)
            }
        }
    }

    private func restartNode() {
        round += 1
        waiting = 0
        node.stop()
        node.play()
    }

    private func prepare(_ next: Kind) -> Bool {
        if let engine, engine.isRunning, kind == next { return true }
        let now = ProcessInfo.processInfo.systemUptime
        guard now >= retryAt else { return false }
        stopEngine()
        guard let plain = AVAudioFormat(standardFormatWithSampleRate: next.rate, channels: next.channels) else { return false }
        let engine = AVAudioEngine()
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: plain)
        do {
            try engine.start()
        } catch {
            // No loudspeaker, for example. The picture goes on.
            LogRecorder.shared.note(.problem(.sound, code: (error as NSError).code))
            engine.detach(node)
            retryAt = now + Self.retryPause
            return false
        }
        observer = NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: nil) { [weak self] _ in
            // Headphones came or went: the next packet starts anew. Not in the call itself, that would block the engine.
            self?.queue.async { [weak self] in self?.stopEngine() }
        }
        self.engine = engine
        self.plain = plain
        decoder = Self.decoder(to: plain)
        kind = next
        restartNode()
        return true
    }

    private func stopEngine() {
        if let observer { NotificationCenter.default.removeObserver(observer) }
        observer = nil
        round += 1
        waiting = 0
        if let engine {
            node.stop()
            engine.stop()
            engine.detach(node)
        }
        engine = nil
        kind = nil
        decoder = nil
    }

    // MARK: - Unpacking

    static func decoder(to plain: AVAudioFormat) -> AVAudioConverter? {
        var packed = AudioStreamBasicDescription(
            mSampleRate: plain.sampleRate, mFormatID: kAudioFormatMPEG4AAC, mFormatFlags: UInt32(MPEG4ObjectID.AAC_LC.rawValue),
            mBytesPerPacket: 0, mFramesPerPacket: framesPerPacket, mBytesPerFrame: 0, mChannelsPerFrame: plain.channelCount,
            mBitsPerChannel: 0, mReserved: 0)
        return AVAudioFormat(streamDescription: &packed).flatMap { AVAudioConverter(from: $0, to: plain) }
    }

    private func decode(_ data: Data, to plain: AVAudioFormat) -> AVAudioPCMBuffer? {
        decoder.flatMap { Self.decode(data, with: $0, to: plain) }
    }

    static func decode(_ data: Data, with decoder: AVAudioConverter, to plain: AVAudioFormat) -> AVAudioPCMBuffer? {
        guard let out = AVAudioPCMBuffer(pcmFormat: plain, frameCapacity: framesPerPacket) else { return nil }
        let packet = AVAudioCompressedBuffer(format: decoder.inputFormat, packetCapacity: 1, maximumPacketSize: data.count)
        data.copyBytes(to: packet.data.assumingMemoryBound(to: UInt8.self), count: data.count)
        packet.byteLength = UInt32(data.count)
        packet.packetCount = 1
        packet.packetDescriptions?[0] = AudioStreamPacketDescription(mStartOffset: 0, mVariableFramesInPacket: 0, mDataByteSize: UInt32(data.count))
        var isTaken = false
        var problem: NSError?
        let status = decoder.convert(to: out, error: &problem) { _, state in
            if isTaken {
                state.pointee = .noDataNow
                return nil
            }
            isTaken = true
            state.pointee = .haveData
            return packet
        }
        return status == .error ? nil : out
    }

    /// 16 bits, little endian, the channels one after the other.
    static func unpack(_ data: Data, to plain: AVAudioFormat) -> AVAudioPCMBuffer? {
        let channels = Int(plain.channelCount)
        let frames = data.count / 2 / channels
        guard frames > 0, let out = AVAudioPCMBuffer(pcmFormat: plain, frameCapacity: AVAudioFrameCount(frames)),
              let target = out.floatChannelData else { return nil }
        out.frameLength = AVAudioFrameCount(frames)
        data.withUnsafeBytes { bytes in
            for frame in 0..<frames {
                for channel in 0..<channels {
                    let sample = Int16(littleEndian: bytes.loadUnaligned(fromByteOffset: (frame * channels + channel) * 2, as: Int16.self))
                    target[channel][frame] = Float(sample) / 32768
                }
            }
        }
        return out
    }
}
