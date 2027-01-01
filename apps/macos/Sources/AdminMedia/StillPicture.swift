import AdminLogic
import CoreGraphics
import CoreMedia
import Foundation
import ImageIO
import UniformTypeIdentifiers
import VideoToolbox

/// Turns one picture that stands alone into a PNG, as large as it came. The player itself never hands out what it shows.
enum StillPicture {
    static func png(_ picture: PictureParts.Picture, of data: Data, _ format: CMVideoFormatDescription) -> Data? {
        guard let sample = PicturePlayer.sample(picture, of: data, format, at: 0), let image = decode(sample, format) else { return nil }
        let file = NSMutableData()
        guard let target = CGImageDestinationCreateWithData(file as CFMutableData, UTType.png.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(target, image, nil)
        return CGImageDestinationFinalize(target) ? file as Data : nil
    }

    private static func decode(_ sample: CMSampleBuffer, _ format: CMVideoFormatDescription) -> CGImage? {
        var session: VTDecompressionSession?
        guard VTDecompressionSessionCreate(allocator: nil, formatDescription: format, decoderSpecification: nil, imageBufferAttributes: nil,
                                           outputCallback: nil, decompressionSessionOut: &session) == noErr, let session else { return nil }
        defer { VTDecompressionSessionInvalidate(session) }
        let result = Result()
        let status = VTDecompressionSessionDecodeFrame(session, sampleBuffer: sample, flags: [], infoFlagsOut: nil) { status, _, buffer, _, _ in
            guard status == noErr, let buffer else { return }
            var image: CGImage?
            VTCreateCGImageFromCVPixelBuffer(buffer, options: nil, imageOut: &image)
            result.image = image
        }
        guard status == noErr else { return nil }
        // Afterwards nobody writes into the result any more.
        VTDecompressionSessionWaitForAsynchronousFrames(session)
        return result.image
    }

    private final class Result: @unchecked Sendable { var image: CGImage? }
}
