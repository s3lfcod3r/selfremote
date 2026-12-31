import Foundation

public enum FileRules {
    /// "a.txt" becomes "a (2).txt" when the folder already has one: nothing is ever overwritten.
    public static func freeName(_ name: String, taken: some Sequence<String>) -> String {
        let used = Set(taken.map { $0.lowercased() })
        var (stem, ending) = (name, "")
        if let dot = name.lastIndex(of: "."), dot > name.startIndex {
            stem = String(name[..<dot])
            ending = String(name[dot...])
        }
        var free = name
        var count = 2
        while used.contains(free.lowercased()) {
            free = "\(stem) (\(count))\(ending)"
            count += 1
        }
        return free
    }

    /// The name comes from the other computer. On this one it must stay a plain name inside the chosen folder.
    public static func localName(_ name: String) -> String {
        var short = String(name.map { sign -> Character in
            let isControl = sign.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) }
            return isControl || sign == "/" || sign == "\\" || sign == ":" ? "_" : sign
        })
        while short.utf8.count > 240 { short.removeLast() }
        return ["", ".", ".."].contains(short.trimmingCharacters(in: .whitespaces)) ? "_" : short
    }

    public static func join(_ folder: String, _ name: String, separator: String) -> String {
        folder.hasSuffix(separator) ? folder + name : folder + separator + name
    }

    /// Without the marks Windows puts in front of long paths.
    public static func shown(_ path: String) -> String {
        if path.hasPrefix(#"\\?\UNC\"#) { return #"\\"# + path.dropFirst(8) }
        return path.hasPrefix(#"\\?\"#) ? String(path.dropFirst(4)) : path
    }

    public static func sorted(_ entries: [RemoteEntry]) -> [RemoteEntry] {
        entries.sorted { a, b in
            a.isDir != b.isDir ? a.isDir : a.name.localizedStandardCompare(b.name) == .orderedAscending
        }
    }

    /// The person there is being asked right now, or about something else first.
    public static func isAsking(_ error: String) -> Bool { error == "awaiting-consent" || error == "consent-busy" }
    public static func isRefused(_ error: String) -> Bool { error == "consent-denied" || error == "consent-timeout" }
}
