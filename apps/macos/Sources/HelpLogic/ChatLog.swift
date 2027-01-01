import Foundation

/// What two people write to each other. Only in memory, gone with the session, never in the log.
public struct ChatLog: Equatable, Sendable {
    public struct Entry: Equatable, Identifiable, Sendable {
        public let id: Int
        public let isOwn: Bool
        public let text: String
    }

    /// The core counts Unicode scalars.
    public static let mostLetters = 2000
    public static let mostEntries = 300

    public private(set) var entries: [Entry] = []
    public private(set) var unread = 0
    /// While it is open everything counts as read.
    public var isOpen = false { didSet { if isOpen { unread = 0 } } }
    private var next = 0

    public init() {}

    /// Plain text without control characters. Nil when nothing is left.
    public static func plain(_ text: String) -> String? {
        var kept = ""
        var count = 0
        // Letter by letter, so that none is cut in two.
        for letter in text.replacingOccurrences(of: "\r\n", with: "\n") {
            let isBreak = letter == "\n"
            guard isBreak || !letter.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }) else { continue }
            count += letter.unicodeScalars.count
            guard count <= mostLetters else { break }
            kept.append(letter)
        }
        kept = kept.trimmingCharacters(in: .whitespacesAndNewlines)
        return kept.isEmpty ? nil : kept
    }

    /// The text as it was taken, for sending. Nil when there is nothing to send.
    @discardableResult
    public mutating func write(_ text: String) -> String? {
        guard let text = Self.plain(text) else { return nil }
        add(text, isOwn: true)
        return text
    }

    /// True when there is something new to see.
    @discardableResult
    public mutating func receive(_ text: String) -> Bool {
        guard let text = Self.plain(text) else { return false }
        add(text, isOwn: false)
        if !isOpen { unread += 1 }
        return true
    }

    private mutating func add(_ text: String, isOwn: Bool) {
        entries.append(Entry(id: next, isOwn: isOwn, text: text))
        next += 1
        if entries.count > Self.mostEntries { entries.removeFirst(entries.count - Self.mostEntries) }
    }
}
