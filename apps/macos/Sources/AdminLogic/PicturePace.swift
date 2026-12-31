/// When a picture is shown. Pictures that arrive in a bunch are spread over the next moments, so that none is skipped,
/// but never further away than `lead`.
public struct PicturePace: Sendable {
    public struct Plan: Equatable, Sendable {
        public var at: Double
        /// What still waits is old, the new picture stands on its own.
        public var dropsWaiting: Bool
    }

    private static let soon = 0.002
    private static let (narrowStep, normalStep) = (0.009, 0.014)
    /// Longer on the way over the server, where pictures arrive less evenly.
    public var isFar = false
    private var last = 0.0
    private var lead: Double { isFar ? 0.075 : 0.038 }

    public init() {}

    public mutating func reset() { last = 0 }

    public mutating func plan(now: Double, isKey: Bool) -> Plan {
        let waiting = last - now
        var plan = Plan(at: now + Self.soon, dropsWaiting: false)
        if waiting > 0 {
            if isKey, waiting > lead * 0.72 {
                plan.dropsWaiting = true
            } else {
                plan.at = min(now + lead, last + (waiting > lead * 0.52 ? Self.narrowStep : Self.normalStep))
            }
        }
        last = plan.at
        return plan
    }
}
