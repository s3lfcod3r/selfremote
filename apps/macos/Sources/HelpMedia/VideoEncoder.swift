import CoreMedia
import CoreVideo
import Foundation
import HelpLogic
import VideoToolbox

/// Packs pictures with the video chip. One encoder per size and format; the bit rate changes on the fly.
public final class VideoEncoder: @unchecked Sendable {
    public struct Picture: Sendable {
        public let data: Data
        public let isKey: Bool
    }

    public let width: Int
    public let height: Int
    public let isHevc: Bool
    private let session: VTCompressionSession
    private let onProblem: @Sendable (Int) -> Void

    /// `onProblem` gets the code of the system, on any thread.
    public init?(width: Int, height: Int, isHevc: Bool, onProblem: @escaping @Sendable (Int) -> Void = { _ in }) {
        var made: VTCompressionSession?
        let wishes = [kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder: true] as CFDictionary
        let status = VTCompressionSessionCreate(
            allocator: kCFAllocatorDefault,
            width: Int32(width),
            height: Int32(height),
            codecType: isHevc ? kCMVideoCodecType_HEVC : kCMVideoCodecType_H264,
            encoderSpecification: wishes,
            imageBufferAttributes: nil,
            compressedDataAllocator: nil,
            outputCallback: nil,
            refcon: nil,
            compressionSessionOut: &made
        )
        guard status == noErr, let created = made else {
            onProblem(Int(status))
            return nil
        }
        self.onProblem = onProblem
        self.width = width
        self.height = height
        self.isHevc = isHevc
        session = created

        set(kVTCompressionPropertyKey_RealTime, kCFBooleanTrue)
        set(kVTCompressionPropertyKey_AllowFrameReordering, kCFBooleanFalse)
        set(kVTCompressionPropertyKey_MaxFrameDelayCount, 0 as CFNumber)
        set(kVTCompressionPropertyKey_ColorPrimaries, kCVImageBufferColorPrimaries_ITU_R_709_2)
        set(kVTCompressionPropertyKey_TransferFunction, kCVImageBufferTransferFunction_sRGB)
        set(kVTCompressionPropertyKey_YCbCrMatrix, kCVImageBufferYCbCrMatrix_ITU_R_709_2)
        set(kVTCompressionPropertyKey_ProfileLevel,
            isHevc ? kVTProfileLevel_HEVC_Main_AutoLevel : kVTProfileLevel_H264_High_AutoLevel)
        // Whole pictures only at the start and when somebody asks: they are large.
        if !set(kVTCompressionPropertyKey_MaxKeyFrameInterval, Int32.max as CFNumber) {
            set(kVTCompressionPropertyKey_MaxKeyFrameInterval, 100_000 as CFNumber)
        }
        set(kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration, 0.0 as CFNumber)
        VTCompressionSessionPrepareToEncodeFrames(session)
    }

    deinit { VTCompressionSessionInvalidate(session) }

    public func setRate(bitrate: Int, peakBytesPerSecond: Int, fps: Int) {
        set(kVTCompressionPropertyKey_ExpectedFrameRate, fps as CFNumber)
        set(kVTCompressionPropertyKey_AverageBitRate, bitrate as CFNumber)
        let limits = [peakBytesPerSecond as CFNumber, 1 as CFNumber] as CFArray
        set(kVTCompressionPropertyKey_DataRateLimits, limits)
    }

    /// `done` comes on a queue of the system, with nil when there is no picture. False: it will never come.
    public func encode(_ buffer: CVPixelBuffer, timeUs: UInt64, asKey: Bool, done: @escaping @Sendable (Picture?) -> Void) -> Bool {
        let (isHevc, onProblem) = (self.isHevc, self.onProblem)
        let options: CFDictionary? = asKey ? [kVTEncodeFrameOptionKey_ForceKeyFrame: true] as CFDictionary : nil
        let status = VTCompressionSessionEncodeFrame(
            session,
            imageBuffer: buffer,
            presentationTimeStamp: CMTime(value: CMTimeValue(timeUs), timescale: 1_000_000),
            duration: .invalid,
            frameProperties: options,
            infoFlagsOut: nil
        ) { status, _, sample in
            if status != noErr { onProblem(Int(status)) }
            guard status == noErr, let sample else { return done(nil) }
            done(Self.unpack(sample, isHevc: isHevc))
        }
        if status != noErr { onProblem(Int(status)) }
        return status == noErr
    }

    /// Waits for everything that is still underway.
    public func finish() {
        VTCompressionSessionCompleteFrames(session, untilPresentationTimeStamp: .invalid)
    }

    @discardableResult
    private func set(_ key: CFString, _ value: CFTypeRef?) -> Bool {
        VTSessionSetProperty(session, key: key, value: value) == noErr
    }

    private static func unpack(_ sample: CMSampleBuffer, isHevc: Bool) -> Picture? {
        guard let format = CMSampleBufferGetFormatDescription(sample),
              let block = CMSampleBufferGetDataBuffer(sample) else { return nil }
        let isKey = !isDependent(sample)
        guard let (sets, lengthBytes) = parameterSets(format, isHevc: isHevc) else { return nil }

        let length = CMBlockBufferGetDataLength(block)
        guard length > 0 else { return nil }
        // The data may lie in several pieces, a copy is in one.
        var bytes = Data(count: length)
        let status = bytes.withUnsafeMutableBytes { target in
            CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: length, destination: target.baseAddress!)
        }
        guard status == kCMBlockBufferNoErr else { return nil }
        let data = bytes.withUnsafeBytes { AnnexB.convert($0, lengthBytes: lengthBytes, parameterSets: isKey ? sets : []) }
        return data.map { Picture(data: $0, isKey: isKey) }
    }

    private static func isDependent(_ sample: CMSampleBuffer) -> Bool {
        guard let list = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[CFString: Any]],
              let first = list.first else { return false }
        return first[kCMSampleAttachmentKey_NotSync] as? Bool ?? false
    }

    private static func parameterSets(_ format: CMFormatDescription, isHevc: Bool) -> ([Data], Int)? {
        var count = 0
        var lengthBytes: Int32 = 0
        guard parameterSet(format, 0, isHevc, count: &count, lengthBytes: &lengthBytes) != nil else { return nil }
        var sets: [Data] = []
        for index in 0..<count {
            var unusedCount = 0
            var unusedLength: Int32 = 0
            guard let set = parameterSet(format, index, isHevc, count: &unusedCount, lengthBytes: &unusedLength) else { return nil }
            sets.append(set)
        }
        return (sets, Int(lengthBytes))
    }

    private static func parameterSet(
        _ format: CMFormatDescription, _ index: Int, _ isHevc: Bool, count: inout Int, lengthBytes: inout Int32
    ) -> Data? {
        var start: UnsafePointer<UInt8>?
        var size = 0
        let status = isHevc
            ? CMVideoFormatDescriptionGetHEVCParameterSetAtIndex(
                format, parameterSetIndex: index, parameterSetPointerOut: &start, parameterSetSizeOut: &size,
                parameterSetCountOut: &count, nalUnitHeaderLengthOut: &lengthBytes)
            : CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                format, parameterSetIndex: index, parameterSetPointerOut: &start, parameterSetSizeOut: &size,
                parameterSetCountOut: &count, nalUnitHeaderLengthOut: &lengthBytes)
        guard status == noErr, let first = start else { return nil }
        return Data(bytes: first, count: size)
    }
}
