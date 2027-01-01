import CoreGraphics

/// Which screen the other side sees. Its wish counts as long as that screen exists, otherwise the main one is shown.
public struct ScreenChoice: Equatable, Sendable {
    public static let mostScreens = 32

    public private(set) var screens: [AssistScreen] = []
    public private(set) var wanted: UInt32?
    /// The one that is really recorded, once there is a recording.
    public var recorded: UInt32?

    public init() {}

    /// True when something is different.
    public mutating func update(_ next: [AssistScreen]) -> Bool {
        let next = Array(next.prefix(Self.mostScreens))
        guard next != screens else { return false }
        screens = next
        return true
    }

    /// False for a screen that does not exist.
    public mutating func want(_ id: UInt32) -> Bool {
        guard screens.contains(where: { $0.id == id }) else { return false }
        wanted = id
        // The recording follows in a moment.
        recorded = nil
        return true
    }

    /// 0 while there is none.
    public var shown: UInt32 {
        for id in [recorded, wanted] {
            if let id, screens.contains(where: { $0.id == id }) { return id }
        }
        return (screens.first(where: \.isMain) ?? screens.first)?.id ?? 0
    }
}

/// Where a mouse position of the other side lies among all screens.
public enum ScreenPlace {
    /// `x` and `y` count from the top left corner of the shown screen. Nothing outside of it can be reached.
    public static func global(x: Double, y: Double, in screen: CGRect) -> CGPoint? {
        guard x.isFinite, y.isFinite, screen.width >= 1, screen.height >= 1 else { return nil }
        return CGPoint(x: screen.minX + min(max(0, CGFloat(x)), screen.width - 1),
                       y: screen.minY + min(max(0, CGFloat(y)), screen.height - 1))
    }
}
