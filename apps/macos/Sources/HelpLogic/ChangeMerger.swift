import Foundation

/// Turns many changes shortly after each other into one. The first one starts the wait and later ones
/// never extend it, otherwise a steady flow of messages would keep the picture from ever being adapted.
/// Not thread safe: use it on one queue, `schedule` has to come back on the same one.
public final class ChangeMerger {
    public typealias Schedule = (_ delay: TimeInterval, _ work: @escaping () -> Void) -> Void

    private let delay: TimeInterval
    private let schedule: Schedule
    private let apply: () -> Void
    private var isWaiting = false

    public init(delay: TimeInterval, schedule: @escaping Schedule, apply: @escaping () -> Void) {
        self.delay = delay
        self.schedule = schedule
        self.apply = apply
    }

    public func note() {
        guard !isWaiting else { return }
        isWaiting = true
        schedule(delay) { [weak self] in
            guard let self else { return }
            self.isWaiting = false
            self.apply()
        }
    }
}
