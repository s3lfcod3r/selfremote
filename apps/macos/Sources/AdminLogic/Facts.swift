import Foundation
import HelpLogic

/// How the facts about a computer are cut for reading.
public enum Facts {
    public struct Running: Equatable, Sendable {
        public var days: Int
        public var hours: Int
        public var minutes: Int

        public init(days: Int, hours: Int, minutes: Int) {
            self.days = days
            self.hours = hours
            self.minutes = minutes
        }
    }

    public static func running(_ seconds: UInt64) -> Running {
        let minutes = Int(clamping: seconds / 60)
        return Running(days: minutes / 1440, hours: minutes / 60 % 24, minutes: minutes % 60)
    }

    /// Something that cannot be is not shown.
    public static func isPlausible(free: UInt64, of total: UInt64) -> Bool { total > 0 && free <= total }
}

/// The picture a person keeps of the other screen.
public enum PictureFile {
    public static func name(at date: Date = Date(), _ zone: TimeZone = .current) -> String {
        "SelfRemote-\(LogRecorder.stamp(date, "yyyy-MM-dd-HHmmss", zone)).png"
    }
}
