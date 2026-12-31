/// Collects small movements until they are worth a whole step.
public struct ScrollSteps: Sendable {
    // The browser makes the movement of a touchpad smaller by this factor.
    private static let touchpadFactor = 3.5
    private static let most = 4000.0
    private var restX = 0.0
    private var restY = 0.0

    public init() {}

    public mutating func take(deltaX: Double, deltaY: Double, isContinuous: Bool) -> (x: Int32, y: Int32) {
        let factor = isContinuous ? Self.touchpadFactor : 1
        return (Self.whole(&restX, deltaX * factor), Self.whole(&restY, deltaY * factor))
    }

    private static func whole(_ rest: inout Double, _ delta: Double) -> Int32 {
        guard delta.isFinite else { return 0 }
        rest += min(most, max(-most, delta))
        let steps = rest.rounded(.towardZero)
        rest -= steps
        return Int32(steps)
    }
}
