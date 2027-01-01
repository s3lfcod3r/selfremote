import CoreGraphics
import Foundation

/// A packet taken apart: the settings of the decoder and the pictures, without start marks.
public struct PictureParts: Equatable, Sendable {
    public struct Picture: Equatable, Sendable {
        public var ranges: [Range<Int>]
        public var isKey: Bool
        /// With a length of four bytes in front of every part.
        public var packedLength: Int { ranges.reduce(0) { $0 + 4 + $1.count } }
    }

    /// VPS, SPS and PPS for HEVC, SPS and PPS for H.264. Empty when they are not all there.
    public private(set) var settings: [Data] = []
    public private(set) var pictures: [Picture] = []

    /// `packet` starts at index 0.
    public init(_ packet: Data, isHevc: Bool) {
        let bytes = [UInt8](packet)
        var found: [UInt8: Data] = [:]
        for range in Self.parts(of: bytes) {
            let kind = isHevc ? (bytes[range.lowerBound] >> 1) & 0x3F : bytes[range.lowerBound] & 0x1F
            switch (isHevc, kind) {
            case (true, 32...34), (false, 7...8):
                found[kind] = Data(bytes[range])
            case (true, 0...9), (true, 16...21), (false, 1), (false, 5):
                add(range, isKey: isHevc ? kind >= 16 : kind == 5, startsPicture: Self.startsPicture(bytes, range, isHevc: isHevc))
            default:
                break
            }
        }
        let wanted: [UInt8] = isHevc ? [32, 33, 34] : [7, 8]
        let all = wanted.compactMap { found[$0] }
        if all.count == wanted.count { settings = all }
    }

    private mutating func add(_ range: Range<Int>, isKey: Bool, startsPicture: Bool) {
        if let last = pictures.indices.last, !startsPicture, pictures[last].isKey == isKey {
            pictures[last].ranges.append(range)
        } else {
            pictures.append(Picture(ranges: [range], isKey: isKey))
        }
    }

    /// The first bit after the header says whether this part is the first one of a picture.
    private static func startsPicture(_ bytes: [UInt8], _ range: Range<Int>, isHevc: Bool) -> Bool {
        let at = range.lowerBound + (isHevc ? 2 : 1)
        return at >= range.upperBound || bytes[at] & 0x80 != 0
    }

    /// What stands between the start marks 00 00 01 and 00 00 00 01.
    static func parts(of bytes: [UInt8]) -> [Range<Int>] {
        var result: [Range<Int>] = []
        var start: Int?
        var at = 0
        while at + 2 < bytes.count {
            guard bytes[at] == 0, bytes[at + 1] == 0, bytes[at + 2] == 1 else {
                at += 1
                continue
            }
            let end = at > 0 && bytes[at - 1] == 0 ? at - 1 : at
            if let start, start < end { result.append(start..<end) }
            at += 3
            start = at
        }
        if let start, start < bytes.count { result.append(start..<bytes.count) }
        return result
    }
}

/// Counts what arrives. After two seconds without a picture there is no number any more.
public struct PictureCounter: Sendable {
    private static let window: TimeInterval = 1
    private static let stale: TimeInterval = 2
    private var arrivals: [(at: TimeInterval, bytes: Int)] = []

    public init() {}

    public mutating func add(bytes: Int, at now: TimeInterval) {
        arrivals.append((now, bytes))
        arrivals.removeAll { now - $0.at > Self.stale }
    }

    public func numbers(at now: TimeInterval) -> (fps: Int, kbps: Int) {
        let recent = arrivals.filter { now - $0.at <= Self.window && now >= $0.at }
        return (recent.count, recent.reduce(0) { $0 + $1.bytes } * 8 / 1000)
    }

    public var last: TimeInterval? { arrivals.last?.at }
}

/// Where the picture stands in the view and what a point in it means on the other side.
public struct PicturePlace: Equatable, Sendable {
    public var view: CGSize
    public var picture: CGSize
    /// The size mouse positions are counted in over there.
    public var screen: CGSize

    public init(view: CGSize, picture: CGSize, screen: CGSize) {
        self.view = view
        self.picture = picture
        self.screen = screen
    }

    /// As large as possible, in the middle.
    public var frame: CGRect {
        guard view.width > 0, view.height > 0, picture.width > 0, picture.height > 0 else { return .zero }
        let scale = min(view.width / picture.width, view.height / picture.height)
        let size = CGSize(width: picture.width * scale, height: picture.height * scale)
        return CGRect(x: (view.width - size.width) / 2, y: (view.height - size.height) / 2, width: size.width, height: size.height)
    }

    /// `point` counts from the top left corner of the view. Beside the picture it is the nearest edge.
    public func remote(_ point: CGPoint) -> CGPoint? {
        guard screen.width > 0, screen.height > 0, let part = part(point) else { return nil }
        return CGPoint(x: part.x * screen.width, y: part.y * screen.height)
    }

    /// The same as a part of the picture, 0 to 1.
    public func part(_ point: CGPoint) -> CGPoint? {
        let frame = self.frame
        guard frame.width > 0, frame.height > 0 else { return nil }
        return CGPoint(x: min(1, max(0, (point.x - frame.minX) / frame.width)), y: min(1, max(0, (point.y - frame.minY) / frame.height)))
    }
}
