import Foundation

/// The file that unlocks this program. Everything that can be said without the key of the server is said here, so that
/// the person learns what is wrong. Whether the signature is genuine is decided by the core alone.
public enum KeyFile: Equatable, Sendable {
    case plausible, notAKey, expired, otherDevice

    public static let mostBytes = 1024

    public static func judge(_ bytes: Data, device: String, now: Date = Date()) -> KeyFile {
        guard bytes.count <= mostBytes, let text = String(data: bytes, encoding: .utf8) else { return .notAKey }
        let parts = text.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ".", omittingEmptySubsequences: false).map(String.init)
        // A backup of the server's own key is no key file: it must never lie on a device like this one.
        guard parts.count == 4, parts[0] == "v1", isHex(parts[1], 64), isHex(parts[3], 128), let expires = UInt64(parts[2]) else { return .notAKey }
        guard parts[1].lowercased() == device.lowercased() else { return .otherDevice }
        return Double(expires) > now.timeIntervalSince1970 * 1000 ? .plausible : .expired
    }

    private static func isHex(_ text: String, _ length: Int) -> Bool {
        text.utf8.count == length && text.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) || (65...70).contains($0) }
    }
}
