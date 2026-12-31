import Foundation

/// The server this program belongs to. The place is empty after building; the server a person
/// downloads the program from writes its address and public key there (container/src/server-block.js).
public struct ServerBlock: Equatable, Sendable {
    public static let length = 512
    /// The signature of the bundle leaves out exactly this file, so it can be filled afterwards.
    public static let place = "Contents/Resources/en.lproj/locversion.plist"
    private static let mark = "SELFREMOTE-SERVER-1\n"

    public let address: String
    public let root: String
    public let host: String

    public static func read(bundle: URL) -> ServerBlock? {
        guard let file = try? FileHandle(forReadingFrom: bundle.appendingPathComponent(place)) else { return nil }
        defer { try? file.close() }
        // One byte more shows a file that is too long.
        guard let bytes = try? file.read(upToCount: length + 1) else { return nil }
        return parse(bytes)
    }

    /// Anybody could have changed the file: only a plain address and a key are taken. The core checks both again.
    public static func parse(_ bytes: Data) -> ServerBlock? {
        guard bytes.count == length, let text = String(data: bytes, encoding: .ascii), text.hasPrefix(mark) else { return nil }
        let lines = text.dropFirst(mark.count).split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        guard lines.count == 3, lines[2].allSatisfy({ $0 == " " }), isKey(lines[1]) else { return nil }
        guard let host = plainHost(of: lines[0]) else { return nil }
        return ServerBlock(address: lines[0], root: lines[1], host: host)
    }

    private static func isKey(_ text: String) -> Bool {
        text.utf8.count == 64 && text.utf8.allSatisfy { byte in
            (48...57).contains(byte) || (97...102).contains(byte) || (65...70).contains(byte)
        }
    }

    /// `https://name`, or `http://address:port` inside a private network. Returns what the person gets to see.
    private static func plainHost(of address: String) -> String? {
        guard let parts = URLComponents(string: address), let host = parts.host, !host.isEmpty else { return nil }
        guard parts.user == nil, parts.password == nil, parts.query == nil, parts.fragment == nil else { return nil }
        guard parts.path.isEmpty || parts.path == "/" else { return nil }
        let isPlain = host.utf8.allSatisfy { byte in
            (48...57).contains(byte) || (97...122).contains(byte) || (65...90).contains(byte) || byte == 45 || byte == 46
        }
        guard isPlain else { return nil }
        switch parts.scheme {
        case "https": return host
        case "http": return isPrivate(host) ? host : nil
        default: return nil
        }
    }

    private static func isPrivate(_ host: String) -> Bool {
        let fields = host.split(separator: ".", omittingEmptySubsequences: false)
        let numbers = fields.compactMap { UInt8($0) }
        guard fields.count == 4, numbers.count == 4 else { return false }
        switch (numbers[0], numbers[1]) {
        case (10, _), (127, _), (192, 168), (172, 16...31): return true
        default: return false
        }
    }
}
