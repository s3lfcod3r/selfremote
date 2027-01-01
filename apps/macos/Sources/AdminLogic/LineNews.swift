import Foundation

/// Why there is no session.
public enum Refusal: Equatable, Sendable { case declined, noReply, busy, unknownNumber, tooOften, unreachable }

/// What the core says about the way to the other computer.
public enum LineNews: Equatable, Sendable {
    case step
    /// The other person is looking at the question.
    case waiting
    case connected(name: String)
    case failed(Refusal)
    case lost
    /// The other person has ended the session. The core says it right before the line is lost.
    case ended

    private static let connectedMark = "connected to host:"
    private static let failedMark = "connect failed:"
    // The core uses these two sentences for everything that must not say more to someone who guesses numbers.
    private static let unknown = "设备代码不存在或访问密码错误"
    private static let limit = "尝试次数过多"

    public init(_ status: String) {
        if status.hasPrefix(Self.connectedMark) {
            self = .connected(name: Self.plainName(String(status.dropFirst(Self.connectedMark.count))))
        } else if status.hasPrefix(Self.failedMark) {
            self = .failed(Self.refusal(status))
        } else if status == "disconnected from host" {
            self = .lost
        } else if status == "session ended by host" {
            self = .ended
        } else if status == "awaiting consent" {
            self = .waiting
        } else {
            self = .step
        }
    }

    private static func refusal(_ status: String) -> Refusal {
        if status.contains("consent-denied") { return .declined }
        if status.contains("consent-timeout") { return .noReply }
        if status.contains("consent-busy") { return .busy }
        if status.contains(limit) { return .tooOften }
        return status.contains(unknown) ? .unknownNumber : .unreachable
    }

    /// The core adds the way in Chinese in brackets.
    private static func plainName(_ text: String) -> String {
        var name = text.trimmingCharacters(in: .whitespaces)
        if name.hasSuffix(")"), let bracket = name.range(of: " (", options: .backwards),
           name[bracket.upperBound...].unicodeScalars.contains(where: { (0x4E00...0x9FFF).contains($0.value) }) {
            name = String(name[..<bracket.lowerBound])
        }
        return name
    }
}

/// After a gap the other computer lets the same device back in for two minutes without a new question.
public enum Resume {
    public static let longest: TimeInterval = 120
    private static let pauses: [TimeInterval] = [0.5, 1, 2, 4]

    public static func pause(before attempt: Int) -> TimeInterval { pauses[min(max(0, attempt), pauses.count - 1)] }

    /// Someone who refuses or has ended the session is not asked again and again.
    public static func goesOn(after refusal: Refusal, lostFor seconds: TimeInterval) -> Bool {
        switch refusal {
        case .declined, .noReply, .busy: return false
        case .unknownNumber, .tooOften, .unreachable: return seconds < longest
        }
    }
}

/// After a restart the other computer comes back with a number that is already known. Its person is asked again.
public struct ComeBack: Equatable, Sendable {
    public static let longest: TimeInterval = 15 * 60
    private static let pauses: [TimeInterval] = [5, 6, 7, 8]
    /// A server that is asked too often needs a rest.
    private static let restPause: TimeInterval = 30

    public let number: String
    private let since: TimeInterval
    private var attempts = 0

    /// Nil when the other side has sent something that is not a number.
    public init?(number: String, at now: TimeInterval) {
        guard DeviceNumber.isComplete(number) else { return nil }
        self.number = DeviceNumber.digits(number)
        since = now
    }

    public static let firstPause = pauses[0]

    /// Seconds until the next call, or nil when it is over: the person has answered, or it takes too long.
    public mutating func pause(after refusal: Refusal, at now: TimeInterval) -> TimeInterval? {
        switch refusal {
        case .declined, .noReply, .busy: return nil
        case .unknownNumber, .tooOften, .unreachable: break
        }
        guard now - since < Self.longest else { return nil }
        attempts += 1
        return refusal == .tooOften ? Self.restPause : Self.pauses[min(attempts, Self.pauses.count - 1)]
    }
}
