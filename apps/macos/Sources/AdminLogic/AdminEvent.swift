import Foundation
import HelpLogic

public struct RemotePlace: Decodable, Equatable, Sendable {
    public var label: String
    public var path: String
    public var kind: String

    public init(label: String, path: String, kind: String) {
        self.label = label
        self.path = path
        self.kind = kind
    }
}

public struct RemoteEntry: Decodable, Equatable, Sendable {
    public var name: String
    public var path: String
    public var isDir: Bool
    public var isSymlink: Bool
    public var size: UInt64

    public init(name: String, path: String, isDir: Bool, isSymlink: Bool = false, size: UInt64 = 0) {
        self.name = name
        self.path = path
        self.isDir = isDir
        self.isSymlink = isSymlink
        self.size = size
    }
}

/// The answer to a question about files; which part is filled depends on the question.
public struct RemoteListing: Decodable, Equatable, Sendable {
    public var pathSeparator: String?
    public var roots: [RemotePlace]?
    public var path: String?
    public var parentPath: String?
    public var entries: [RemoteEntry]?

    public init() {}
}

public struct RemoteWindowSize: Decodable, Equatable, Sendable {
    public var windowId: UInt32
    public var width: Double
    public var height: Double
}

/// A message from the computer that is helped, as the core hands it over in JSON.
public struct AdminEvent: Decodable, Sendable {
    public var type: String
    public var windows: [RemoteWindowSize]?

    public var linkMode: String?
    public var rttMs: Int?
    public var peerOs: String?
    public var canControl: Bool?

    public var clipKind: Int?
    public var text: String?
    /// The shape of the pointer over there.
    public var kind: String?

    public var reqId: UInt64?
    public var ok: Bool?
    public var error: String?
    public var resultJson: RemoteListing?

    public var transferId: String?
    public var totalBytes: UInt64?
    public var transferredBytes: UInt64?
    public var state: Int?

    public var termId: UInt32?
    public var dataB64: String?
    public var assist: Assist?

    public static func decode(_ json: Data) -> AdminEvent? {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(AdminEvent.self, from: json)
    }
}

/// What kind of computer is on the other side.
public enum RemoteSystem: Equatable, Sendable {
    case windows, linux, mac, android

    public init(name: String) {
        let name = name.lowercased()
        if name.contains("android") {
            self = .android
        } else if name.contains("mac") || name.contains("darwin") {
            self = .mac
        } else if name.contains("linux") {
            self = .linux
        } else {
            self = .windows
        }
    }

    public var hasTerminal: Bool { self != .android }
}
