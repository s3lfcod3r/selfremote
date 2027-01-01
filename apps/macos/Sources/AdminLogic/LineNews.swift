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
