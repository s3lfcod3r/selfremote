import Foundation

/// What a key of this Mac means to a command line.
public enum TerminalKeys {
    private static let escape = "\u{1B}"
    private static let functions: [UInt16: String] = [122: "P", 120: "Q", 99: "R", 118: "S"]
    private static let codes: [UInt16: Int] = [
        114: 2, 117: 3, 116: 5, 121: 6, 96: 15, 97: 17, 98: 18, 100: 19, 101: 20, 109: 21, 103: 23, 111: 24,
    ]

    /// Nil for keys that write something. `letter` is what the key writes without modifiers.
    public static func sequence(key: UInt16, letter: String, held: KeyPlan.Modifiers, usesApplicationCursor: Bool) -> String? {
        let modifier = 1 + (held.contains(.shift) ? 1 : 0) + (held.contains(.option) ? 2 : 0) + (held.contains(.control) ? 4 : 0)
        func edge(_ sign: String, _ plain: String = "[") -> String { escape + (modifier > 1 ? "[1;\(modifier)" : plain) + sign }
        switch key {
        case 36, 76: return "\r"
        case 51: return held.contains(.control) ? "\u{8}" : "\u{7F}"
        case 48: return held.contains(.shift) ? escape + "[Z" : "\t"
        case 53: return escape
        case 126: return edge("A", usesApplicationCursor ? "O" : "[")
        case 125: return edge("B", usesApplicationCursor ? "O" : "[")
        case 124: return edge("C", usesApplicationCursor ? "O" : "[")
        case 123: return edge("D", usesApplicationCursor ? "O" : "[")
        case 115: return edge("H")
        case 119: return edge("F")
        default: break
        }
        if let sign = functions[key] { return edge(sign, "O") }
        if let code = codes[key] { return escape + "[\(code)" + (modifier > 1 ? ";\(modifier)~" : "~") }
        guard held.contains(.control), let sign = letter.lowercased().unicodeScalars.first else { return nil }
        if sign == " " { return "\0" }
        // By the letter, so that Control and Z work on a German keyboard too.
        return (97...122).contains(sign.value) ? String(UnicodeScalar(UInt8(sign.value - 96))) : nil
    }

    /// Without the escape sign a pasted text cannot end the paste mode early and run commands.
    public static func paste(_ text: String, isBracketed: Bool) -> String {
        let plain = text.replacingOccurrences(of: "\r\n", with: "\r").replacingOccurrences(of: "\n", with: "\r")
            .replacingOccurrences(of: escape, with: "")
        return isBracketed ? "\(escape)[200~\(plain)\(escape)[201~" : plain
    }
}
