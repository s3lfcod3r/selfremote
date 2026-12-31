/// Letters travel as text, so both keyboards may have different layouts. Shortcuts and special keys travel as key codes
/// of macOS; every help program translates them.
public enum KeyPlan {
    public struct Modifiers: OptionSet, Hashable, Sendable {
        public let rawValue: UInt32
        public init(rawValue: UInt32) { self.rawValue = rawValue }

        // Bits of the protocol.
        public static let shift = Modifiers(rawValue: 1)
        public static let control = Modifiers(rawValue: 2)
        public static let option = Modifiers(rawValue: 4)
        /// Command on a Mac, the Windows key elsewhere.
        public static let command = Modifiers(rawValue: 8)
    }

    public struct Stroke: Equatable, Sendable {
        public var key: UInt32
        public var modifiers: Modifiers

        public init(key: UInt32, modifiers: Modifiers = []) {
            self.key = key
            self.modifiers = modifiers
        }
    }

    public enum Action: Equatable, Sendable {
        /// The input system of this Mac makes text of it, dead keys included.
        case text
        case stroke(Stroke)
        /// The same, but the clipboard goes first.
        case paste(Stroke)
    }

    private enum Key {
        static let v: UInt32 = 9
        static let returnKey: UInt32 = 36, enter: UInt32 = 76
        static let home: UInt32 = 115, end: UInt32 = 119
        static let left: UInt32 = 123, right: UInt32 = 124, down: UInt32 = 125, up: UInt32 = 126
        static let backspace: UInt32 = 51, delete: UInt32 = 117
        static let special: Set<UInt32> = [
            36, 76, 71, 48, 51, 117, 53, 123, 124, 125, 126, 114, 115, 119, 116, 121,
            122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111,
        ]
    }

    // By the letter and not by the place: on a German keyboard Z and Y are swapped.
    private static let letters: [Character: UInt32] = [
        "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13,
        "e": 14, "r": 15, "y": 16, "t": 17, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46,
        "+": 24, "=": 24, "-": 27, ",": 43, ".": 47, "/": 44, " ": 49,
        "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "9": 25, "7": 26, "8": 28, "0": 29,
    ]

    /// `letter` is what the key writes without modifiers.
    public static func action(key: UInt16, letter: String, held: Modifiers, system: RemoteSystem) -> Action {
        let isShortcut = !held.isDisjoint(with: [.command, .control])
        guard isShortcut || Key.special.contains(UInt32(key)) else { return .text }
        var code = UInt32(key)
        if !Key.special.contains(code), let sign = letter.lowercased().first, let known = letters[sign] { code = known }
        if code == Key.enter { code = Key.returnKey }
        let stroke = system == .mac ? Stroke(key: code, modifiers: held) : foreign(code, held)
        let isPaste = code == Key.v && isShortcut && !held.contains(.option)
        return isPaste ? .paste(stroke) : .stroke(stroke)
    }

    /// Hands that know a Mac: Command does what Control does elsewhere, and the keys for lines and words mean the same.
    private static func foreign(_ key: UInt32, _ held: Modifiers) -> Stroke {
        let shift = held.intersection(.shift)
        if held.contains(.command) {
            switch key {
            case Key.left: return Stroke(key: Key.home, modifiers: shift)
            case Key.right: return Stroke(key: Key.end, modifiers: shift)
            case Key.up: return Stroke(key: Key.home, modifiers: shift.union(.control))
            case Key.down: return Stroke(key: Key.end, modifiers: shift.union(.control))
            default: return Stroke(key: key, modifiers: held.subtracting(.command).union(.control))
            }
        }
        if held.contains(.option), !held.contains(.control), [Key.left, Key.right, Key.backspace, Key.delete].contains(key) {
            return Stroke(key: key, modifiers: held.subtracting(.option).union(.control))
        }
        return Stroke(key: key, modifiers: held)
    }

    /// Keys that this Mac keeps for itself or does not have.
    public enum Special: String, CaseIterable, Sendable { case system, closeTab, switchWindow, closeWindow, tasks, secure }

    public static func special(_ name: Special) -> Stroke {
        switch name {
        case .system: return Stroke(key: 55)
        case .closeTab: return Stroke(key: 13, modifiers: .control)
        case .switchWindow: return Stroke(key: 48, modifiers: .option)
        case .closeWindow: return Stroke(key: 118, modifiers: .option)
        case .tasks: return Stroke(key: 53, modifiers: [.control, .shift])
        case .secure: return Stroke(key: 117, modifiers: [.control, .option])
        }
    }
}

/// How far something is scrolled, in the measure of the other side.
public enum ScrollPlan {
    private static let linesPerStep = 3.0
    // The help program for Windows multiplies pixels by 3.5.
    private static let windowsPixels = 1 / 3.5

    public static func move(dx: Double, dy: Double, isPrecise: Bool, system: RemoteSystem) -> (dx: Double, dy: Double) {
        guard dx.isFinite, dy.isFinite else { return (0, 0) }
        if !isPrecise { return (step(dx), step(dy)) }
        let factor = system == .android ? 1 : windowsPixels
        return (dx * factor, dy * factor)
    }

    /// macOS speeds a wheel up to many lines; at least one whole step goes out for every notch.
    private static func step(_ value: Double) -> Double {
        value == 0 ? 0 : (value < 0 ? -1 : 1) * max(1, min(5, abs(value).rounded())) * linesPerStep
    }
}
