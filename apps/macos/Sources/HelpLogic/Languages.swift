import Foundation

/// The languages of both programs for the Mac. Every text is written in German and English in the code. The others
/// stand in languages/*.tsv, found by exactly these two texts. English is used where the Mac speaks another language.
public struct Languages: Sendable {
    public static let columns = ["en", "de", "fr", "it", "es", "pt", "nl", "pl", "cs", "da", "sv", "fi"]

    private struct Pair: Hashable, Sendable { let english: String, german: String }

    public let code: String
    private let table: [Pair: String]

    /// The first wish of the system that exists here.
    public static func choose(_ wishes: [String]) -> String {
        wishes.lazy.map { String($0.lowercased().prefix { $0.isLetter }) }.first(where: columns.contains) ?? "en"
    }

    public init(wishes: [String] = Locale.preferredLanguages, list: String?) {
        code = Self.choose(wishes)
        let column = Self.columns.firstIndex(of: code) ?? 0
        guard column > 1, let list else { table = [:]; return }
        var table: [Pair: String] = [:]
        for line in list.split(separator: "\n").dropFirst() {
            let cells = line.split(separator: "\t", omittingEmptySubsequences: false).map { Self.plain($0) }
            guard cells.count == Self.columns.count else { continue }
            table[Pair(english: cells[0], german: cells[1])] = cells[column]
        }
        self.table = table
    }

    /// The list that lies in the program.
    public init(bundle: Bundle) {
        self.init(list: bundle.url(forResource: "languages", withExtension: "tsv").flatMap { try? String(contentsOf: $0, encoding: .utf8) })
    }

    /// The values go into {0}, {1} … in one go, so that a value with braces stays as it is.
    public func pick(_ german: String, _ english: String, _ values: [Any] = []) -> String {
        let text = code == "de" ? german : code == "en" ? english : table[Pair(english: english, german: german)] ?? english
        guard !values.isEmpty else { return text }
        var done = "", rest = text[...]
        while let open = rest.firstIndex(of: "{") {
            done += rest[..<open]
            rest = rest[open...]
            if let close = rest.firstIndex(of: "}"), let number = Int(rest[rest.index(after: open)..<close]), values.indices.contains(number) {
                done += "\(values[number])"
                rest = rest[rest.index(after: close)...]
            } else {
                done += "{"
                rest = rest.dropFirst()
            }
        }
        return done + rest
    }

    private static func plain(_ cell: Substring) -> String {
        cell.contains("\\") ? cell.replacingOccurrences(of: "\\n", with: "\n").replacingOccurrences(of: "\\\\", with: "\\") : String(cell)
    }
}
