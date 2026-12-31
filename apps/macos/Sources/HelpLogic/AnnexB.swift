import Foundation

/// The encoder writes a length in front of every part of a picture, browsers expect start marks.
public enum AnnexB {
    private static let startMark: [UInt8] = [0, 0, 0, 1]

    /// Nil when the lengths do not fit the data.
    public static func convert(_ picture: UnsafeRawBufferPointer, lengthBytes: Int, parameterSets: [Data]) -> Data? {
        guard (1...4).contains(lengthBytes) else { return nil }
        var out = Data()
        out.reserveCapacity(picture.count + parameterSets.reduce(64) { $0 + $1.count + startMark.count })
        for set in parameterSets {
            out.append(contentsOf: startMark)
            out.append(set)
        }
        var at = 0
        while at < picture.count {
            guard at + lengthBytes <= picture.count else { return nil }
            var length = 0
            for offset in 0..<lengthBytes { length = length << 8 | Int(picture[at + offset]) }
            at += lengthBytes
            guard length > 0, length <= picture.count - at else { return nil }
            out.append(contentsOf: startMark)
            out.append(contentsOf: UnsafeRawBufferPointer(rebasing: picture[at..<(at + length)]))
            at += length
        }
        return out
    }
}
