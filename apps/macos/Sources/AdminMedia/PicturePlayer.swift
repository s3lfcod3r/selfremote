import AdminLogic
@preconcurrency import AVFoundation
import CoreMedia
import HelpLogic
import QuartzCore
import VideoToolbox

/// Shows the pictures of the other computer. The system decodes H.264 and HEVC, in hardware where the Mac can.
public final class PicturePlayer: @unchecked Sendable {
    private static let keyPause = 0.35
    private static let mostHevcFailures = 3
    private static let stillPatience = 5.0

    public static var canHevc: Bool { VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC) }

    public let layer = AVSampleBufferDisplayLayer()
    private let renderer: AVSampleBufferVideoRenderer
    private let clock: CMTimebase?
    private let queue = DispatchQueue(label: "selfremote.picture", qos: .userInteractive)

    /// All three come on the queue of the player.
    private let onSize: @Sendable (CGSize) -> Void
    private let onKeyNeeded: @Sendable () -> Void
    private let onHevcTrouble: @Sendable () -> Void

    private var format: CMVideoFormatDescription?
    private var settings: [Data] = []
    private var isHevc = false
    private var needsKey = true
    private var lastAsked = -Double.infinity
    private var hevcFailures = 0
    private var pace = PicturePace()
    private var size = CGSize.zero
    private var still: (@Sendable (Data?) -> Void)?
    private var stillNumber = 0

    /// On the main thread.
    public init(onSize: @escaping @Sendable (CGSize) -> Void, onKeyNeeded: @escaping @Sendable () -> Void,
                onHevcTrouble: @escaping @Sendable () -> Void) {
        self.onSize = onSize
        self.onKeyNeeded = onKeyNeeded
        self.onHevcTrouble = onHevcTrouble
        renderer = layer.sampleBufferRenderer
        var base: CMTimebase?
        let host = CMClockGetHostTimeClock()
        if CMTimebaseCreateWithSourceClock(allocator: kCFAllocatorDefault, sourceClock: host, timebaseOut: &base) == noErr, let base {
            CMTimebaseSetTime(base, time: CMClockGetTime(host))
            CMTimebaseSetRate(base, rate: 1)
            layer.controlTimebase = base
        }
        clock = base
        layer.videoGravity = .resize
        layer.backgroundColor = CGColor(gray: 0, alpha: 1)
    }

    /// Any thread. `data` is a copy that belongs to the player.
    public func play(_ data: Data, isHevc: Bool, isKey: Bool) {
        queue.async { [self] in show(data, isHevc: isHevc, isKey: isKey) }
    }

    /// Before the first picture of a new line. The last picture stays until then.
    public func startOver() {
        queue.async { [self] in
            needsKey = true
            hevcFailures = 0
            pace.reset()
            renderer.flush()
        }
    }

    /// The next picture that stands alone, as a PNG in full size. Nil when none comes in time. On any thread.
    public func takeStill(_ done: @escaping @Sendable (Data?) -> Void) {
        queue.async { [self] in
            still?(nil)
            still = done
            stillNumber += 1
            let number = stillNumber
            onKeyNeeded()
            queue.asyncAfter(deadline: .now() + Self.stillPatience) { [weak self] in
                guard let self, self.stillNumber == number, let late = self.still else { return }
                self.still = nil
                late(nil)
            }
        }
    }

    private func handStill(_ picture: PictureParts.Picture, of data: Data, _ format: CMVideoFormatDescription) {
        guard let done = still else { return }
        still = nil
        // Packing takes longer than a picture may wait.
        DispatchQueue.global(qos: .userInitiated).async { done(StillPicture.png(picture, of: data, format)) }
    }

    public func setFar(_ isFar: Bool) {
        queue.async { [self] in pace.isFar = isFar }
    }

    private func show(_ data: Data, isHevc: Bool, isKey: Bool) {
        let parts = PictureParts(data, isHevc: isHevc)
        if !parts.settings.isEmpty, parts.settings != settings || isHevc != self.isHevc || format == nil {
            settings = parts.settings
            self.isHevc = isHevc
            format = Self.format(settings, isHevc: isHevc)
            if format == nil { LogRecorder.shared.note(.problem(.decoder, code: 1)) }
        }
        checkHealth()
        guard let format, isHevc == self.isHevc else { return askForKey() }
        for picture in parts.pictures {
            let standsAlone = isKey || picture.isKey
            if needsKey, !standsAlone {
                askForKey()
                continue
            }
            show(picture, of: data, format, isKey: standsAlone)
            if standsAlone { handStill(picture, of: data, format) }
        }
    }

    /// After a sleep or a broken picture the decoder needs a fresh start.
    private func checkHealth() {
        let hasFailed = renderer.status == .failed
        guard hasFailed || renderer.requiresFlushToResumeDecoding else { return }
        if hasFailed {
            LogRecorder.shared.note(.problem(.decoder, code: (renderer.error as NSError?)?.code ?? 0))
            if isHevc {
                hevcFailures += 1
                if hevcFailures == Self.mostHevcFailures { onHevcTrouble() }
            }
        }
        renderer.flush()
        pace.reset()
        needsKey = true
    }

    private func askForKey() {
        let now = CACurrentMediaTime()
        guard now - lastAsked >= Self.keyPause else { return }
        lastAsked = now
        onKeyNeeded()
    }

    private func show(_ picture: PictureParts.Picture, of data: Data, _ format: CMVideoFormatDescription, isKey: Bool) {
        let now = clock.map { CMTimebaseGetTime($0).seconds } ?? CMClockGetTime(CMClockGetHostTimeClock()).seconds
        let plan = pace.plan(now: now, isKey: isKey)
        guard let sample = Self.sample(picture, of: data, format, at: plan.at) else { return }
        if plan.dropsWaiting { renderer.flush() }
        if needsKey || plan.dropsWaiting { Self.showAtOnce(sample) }
        needsKey = false
        renderer.enqueue(sample)

        let dimensions = CMVideoFormatDescriptionGetDimensions(format)
        let next = CGSize(width: Int(dimensions.width), height: Int(dimensions.height))
        if next != size {
            size = next
            onSize(next)
        }
    }

    // MARK: - Packing for the system

    static func sample(_ picture: PictureParts.Picture, of data: Data, _ format: CMVideoFormatDescription, at seconds: Double) -> CMSampleBuffer? {
        let length = picture.packedLength
        var block: CMBlockBuffer?
        guard CMBlockBufferCreateWithMemoryBlock(
            allocator: kCFAllocatorDefault, memoryBlock: nil, blockLength: length, blockAllocator: kCFAllocatorDefault,
            customBlockSource: nil, offsetToData: 0, dataLength: length, flags: kCMBlockBufferAssureMemoryNowFlag,
            blockBufferOut: &block) == kCMBlockBufferNoErr, let block else { return nil }
        var target: UnsafeMutablePointer<CChar>?
        guard CMBlockBufferGetDataPointer(block, atOffset: 0, lengthAtOffsetOut: nil, totalLengthOut: nil,
                                          dataPointerOut: &target) == kCMBlockBufferNoErr, let target else { return nil }
        data.withUnsafeBytes { source in
            guard let start = source.baseAddress else { return }
            var at = 0
            for range in picture.ranges {
                var count = UInt32(range.count).bigEndian
                memcpy(target + at, &count, 4)
                memcpy(target + at + 4, start + range.lowerBound, range.count)
                at += 4 + range.count
            }
        }
        var timing = CMSampleTimingInfo(duration: .invalid, presentationTimeStamp: CMTime(seconds: seconds, preferredTimescale: 1_000_000),
                                        decodeTimeStamp: .invalid)
        var size = length
        var sample: CMSampleBuffer?
        guard CMSampleBufferCreateReady(
            allocator: kCFAllocatorDefault, dataBuffer: block, formatDescription: format, sampleCount: 1,
            sampleTimingEntryCount: 1, sampleTimingArray: &timing, sampleSizeEntryCount: 1, sampleSizeArray: &size,
            sampleBufferOut: &sample) == noErr else { return nil }
        return sample
    }

    private static func showAtOnce(_ sample: CMSampleBuffer) {
        guard let list = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true), CFArrayGetCount(list) > 0 else { return }
        let entry = unsafeBitCast(CFArrayGetValueAtIndex(list, 0), to: CFMutableDictionary.self)
        CFDictionarySetValue(entry, Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
                             Unmanaged.passUnretained(kCFBooleanTrue).toOpaque())
    }

    static func format(_ settings: [Data], isHevc: Bool) -> CMVideoFormatDescription? {
        // One block of memory, so that all pointers stay valid during the call.
        var bytes: [UInt8] = []
        for set in settings { bytes.append(contentsOf: set) }
        let sizes = settings.map(\.count)
        var made: CMVideoFormatDescription?
        let status = bytes.withUnsafeBufferPointer { buffer -> OSStatus in
            guard let start = buffer.baseAddress else { return -1 }
            var pointers: [UnsafePointer<UInt8>] = []
            var at = 0
            for size in sizes {
                pointers.append(start + at)
                at += size
            }
            if isHevc {
                return CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                    allocator: kCFAllocatorDefault, parameterSetCount: sizes.count, parameterSetPointers: pointers,
                    parameterSetSizes: sizes, nalUnitHeaderLength: 4, extensions: nil, formatDescriptionOut: &made)
            }
            return CMVideoFormatDescriptionCreateFromH264ParameterSets(
                allocator: kCFAllocatorDefault, parameterSetCount: sizes.count, parameterSetPointers: pointers,
                parameterSetSizes: sizes, nalUnitHeaderLength: 4, formatDescriptionOut: &made)
        }
        guard status == noErr, let made else { return nil }
        return withColours(made, isHevc ? kCMVideoCodecType_HEVC : kCMVideoCodecType_H264)
    }

    /// Some encoders do not say how the colours are meant. All help programs send BT.709.
    private static func withColours(_ format: CMVideoFormatDescription, _ codec: CMVideoCodecType) -> CMVideoFormatDescription {
        var extensions = (CMFormatDescriptionGetExtensions(format) as? [CFString: Any]) ?? [:]
        let wanted: [(CFString, CFString)] = [
            (kCMFormatDescriptionExtension_ColorPrimaries, kCMFormatDescriptionColorPrimaries_ITU_R_709_2),
            (kCMFormatDescriptionExtension_TransferFunction, kCMFormatDescriptionTransferFunction_ITU_R_709_2),
            (kCMFormatDescriptionExtension_YCbCrMatrix, kCMFormatDescriptionYCbCrMatrix_ITU_R_709_2),
        ]
        let missing = wanted.filter { extensions[$0.0] == nil }
        guard !missing.isEmpty else { return format }
        for (name, value) in missing { extensions[name] = value }
        let size = CMVideoFormatDescriptionGetDimensions(format)
        var made: CMVideoFormatDescription?
        let status = CMVideoFormatDescriptionCreate(allocator: kCFAllocatorDefault, codecType: codec, width: size.width, height: size.height,
                                                    extensions: extensions as CFDictionary, formatDescriptionOut: &made)
        return status == noErr ? made ?? format : format
    }
}
