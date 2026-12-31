/// The other side usually sits at a Windows keyboard. This turns its shortcuts into what they mean on a Mac.
/// Key codes are those of macOS already, the browser translates them.
public enum KeyMapping {
    public struct Modifiers: OptionSet, Hashable, Sendable {
        public let rawValue: UInt32
        public init(rawValue: UInt32) { self.rawValue = rawValue }

        // Bits of the protocol. `control` and `alt` are the keys of the other side.
        public static let shift = Modifiers(rawValue: 1)
        public static let control = Modifiers(rawValue: 2)
        public static let option = Modifiers(rawValue: 4)
        public static let command = Modifiers(rawValue: 8)
    }

    public struct Stroke: Equatable, Sendable {
        public var key: UInt16
        public var modifiers: Modifiers

        public init(key: UInt16, modifiers: Modifiers) {
            self.key = key
            self.modifiers = modifiers
        }
    }

    private enum Key {
        static let q: UInt16 = 12, tab: UInt16 = 48, space: UInt16 = 49, backspace: UInt16 = 51, escape: UInt16 = 53
        static let enter: UInt16 = 36, padEnter: UInt16 = 76
        static let commandLeft: UInt16 = 55, commandRight: UInt16 = 54
        static let home: UInt16 = 115, end: UInt16 = 119, delete: UInt16 = 117, f4: UInt16 = 118
        static let left: UInt16 = 123, right: UInt16 = 124, down: UInt16 = 125, up: UInt16 = 126
        static let modifiers: Set<UInt16> = [54, 55, 56, 58, 59, 60, 61, 62]
        static let function: Set<UInt16> = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111]
    }

    /// Nil for what a Mac does not have.
    public static func translate(key: UInt32, modifiers raw: UInt32) -> Stroke? {
        guard let key = UInt16(exactly: key), key < 128 else { return nil }
        let held = Modifiers(rawValue: raw & 15)
        let shift = held.intersection(.shift)

        switch key {
        case Key.commandLeft, Key.commandRight:
            // The Windows key opens the search.
            return Stroke(key: Key.space, modifiers: .command)
        case _ where Key.modifiers.contains(key):
            // They come along with the key they belong to.
            return nil
        case Key.delete where held.isSuperset(of: [.control, .option]):
            return nil
        case Key.escape where held.isSuperset(of: [.control, .shift]):
            return Stroke(key: key, modifiers: [.command, .option])
        case Key.tab where held.contains(.option):
            return Stroke(key: key, modifiers: shift.union(.command))
        case Key.f4 where held.contains(.option):
            return Stroke(key: Key.q, modifiers: .command)
        case Key.home, Key.end:
            let isStart = key == Key.home
            let target = held.contains(.control) ? (isStart ? Key.up : Key.down) : (isStart ? Key.left : Key.right)
            return Stroke(key: target, modifiers: shift.union(.command))
        case Key.left, Key.right, Key.up, Key.down, Key.backspace, Key.delete:
            return Stroke(key: key, modifiers: replaceControl(in: held, with: .option))
        case Key.tab, Key.escape:
            return Stroke(key: key, modifiers: held)
        case _ where Key.function.contains(key):
            return Stroke(key: key, modifiers: held)
        default:
            return Stroke(key: key == Key.padEnter ? Key.enter : key, modifiers: replaceControl(in: held, with: .command))
        }
    }

    private static func replaceControl(in held: Modifiers, with other: Modifiers) -> Modifiers {
        held.contains(.control) ? held.subtracting(.control).union(other) : held
    }
}
