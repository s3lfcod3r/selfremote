import Foundation

/// Nine digits in groups of three.
public enum DeviceNumber {
    public static let length = 9

    public static func digits(_ text: String) -> String { String(text.filter { $0.isASCII && $0.isNumber }.prefix(length)) }

    public static func shown(_ text: String) -> String {
        let all = Array(digits(text))
        return stride(from: 0, to: all.count, by: 3).map { String(all[$0..<min($0 + 3, all.count)]) }.joined(separator: " ")
    }

    public static func isComplete(_ text: String) -> Bool { digits(text).count == length }
}

public struct SavedDevice: Codable, Equatable, Identifiable, Sendable {
    public var id: String
    public var name: String
    public var number: String
    /// Its network cards, when it is an own computer that can be woken up. Missing in the files of older versions.
    public var wakeMacs: [String]?

    public init(id: String, name: String, number: String, wakeMacs: [String]? = nil) {
        self.id = id
        self.name = name
        self.number = number
        self.wakeMacs = wakeMacs
    }

    /// Only addresses that can exist, whatever stands in the file.
    public var wakeAddresses: [String] { WakeAddress.cleaned(wakeMacs ?? []) }
}

/// The address of a network card, as the core takes it: aa:bb:cc:dd:ee:ff.
public enum WakeAddress {
    public static let most = 4
    private static let length = 12
    private static let separators: Set<Character> = [":", "-", "."]

    public static func normal(_ text: String) -> String? {
        let text = text.trimmingCharacters(in: .whitespaces).lowercased()
        guard text.allSatisfy({ $0.isASCII && ($0.isHexDigit || separators.contains($0)) }) else { return nil }
        let digits = Array(text.filter(\.isHexDigit))
        guard digits.count == length, digits.contains(where: { $0 != "0" }), digits.contains(where: { $0 != "f" }) else { return nil }
        return stride(from: 0, to: length, by: 2).map { String(digits[$0...$0 + 1]) }.joined(separator: ":")
    }

    public static func cleaned(_ list: [String]) -> [String] {
        var seen: [String] = []
        for address in list.lazy.compactMap(normal) where !seen.contains(address) {
            seen.append(address)
            if seen.count == most { break }
        }
        return seen
    }
}

/// "My computers", kept in one file next to the key of this device.
public struct DeviceBook: Equatable, Sendable {
    public static let mostDevices = 500
    public static let mostNameLetters = 60
    private static let mostBytes = 1024 * 1024

    public private(set) var devices: [SavedDevice]

    public init(devices: [SavedDevice] = []) { self.devices = devices }

    /// Nil when the file exists but cannot be used. It must not be overwritten then.
    public static func read(_ file: URL) -> DeviceBook? {
        guard FileManager.default.fileExists(atPath: file.path) else { return DeviceBook() }
        guard let data = try? Data(contentsOf: file), data.count <= mostBytes,
              let devices = try? JSONDecoder().decode([SavedDevice].self, from: data) else { return nil }
        return DeviceBook(devices: devices.filter { DeviceNumber.isComplete($0.number) && !$0.id.isEmpty })
    }

    /// Only for this user.
    public func write(_ file: URL) throws {
        try JSONEncoder().encode(devices).write(to: file, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }

    /// The same number stays one entry and gets the new name.
    public func saving(name: String, number: String, id: String = UUID().uuidString) -> DeviceBook? {
        let number = DeviceNumber.digits(number)
        let name = Self.plain(name)
        guard DeviceNumber.isComplete(number), !name.isEmpty else { return nil }
        var next = devices
        if let at = next.firstIndex(where: { $0.number == number }) {
            next[at].name = name
        } else {
            guard next.count < Self.mostDevices else { return nil }
            next.append(SavedDevice(id: id, name: name, number: number))
        }
        return DeviceBook(devices: next.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending })
    }

    public func removing(id: String) -> DeviceBook { DeviceBook(devices: devices.filter { $0.id != id }) }

    public func name(of number: String) -> String? {
        let number = DeviceNumber.digits(number)
        return devices.first { $0.number == number }?.name
    }

    /// The book with the network cards of a saved computer. Nil when there is nothing new to keep.
    public func remembering(wakeMacs: [String], of number: String) -> DeviceBook? {
        let (number, addresses) = (DeviceNumber.digits(number), WakeAddress.cleaned(wakeMacs))
        guard !addresses.isEmpty, let at = devices.firstIndex(where: { $0.number == number }), devices[at].wakeMacs != addresses else { return nil }
        var next = devices
        next[at].wakeMacs = addresses
        return DeviceBook(devices: next)
    }

    static func plain(_ name: String) -> String {
        let line = name.components(separatedBy: .controlCharacters).joined(separator: " ").trimmingCharacters(in: .whitespaces)
        return String(line.prefix(mostNameLetters))
    }

    // MARK: - Who is online

    /// The question for the core.
    public var query: String {
        let list = devices.map { ["id": $0.id, "target": $0.number, "endpoint_id": ""] }
        guard let data = try? JSONSerialization.data(withJSONObject: list) else { return "[]" }
        return String(decoding: data, as: UTF8.self)
    }

    /// Ids of the computers that can be reached.
    public static func online(_ answer: String) -> Set<String>? {
        struct Result: Decodable {
            let id: String
            let online: Bool
        }
        guard let results = try? JSONDecoder().decode([Result].self, from: Data(answer.utf8)) else { return nil }
        return Set(results.filter(\.online).map(\.id))
    }
}
