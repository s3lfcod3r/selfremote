import Foundation
import HelpLogic

/// What became of a question to the other person.
public struct AskNote: Equatable, Sendable {
    public enum State: Equatable, Sendable { case sent, waiting, denied, busy, done, failed, unsupported, noReply }
    public var what: AssistWhat
    public var state: State

    public init(what: AssistWhat, state: State) {
        self.what = what
        self.state = state
    }

    public var isOpen: Bool { state == .sent || state == .waiting }
}

/// Keeps what the other computer offers and what it was asked. An older help program offers nothing, then there is nothing to ask.
public struct AssistDesk: Equatable, Sendable {
    public enum News: Equatable, Sendable {
        case host(AssistHost)
        case text(String)
        case answered(AskNote)
    }

    /// The core over there waits 120 seconds for the person and says nothing afterwards.
    static let longestQuestion: TimeInterval = 130
    /// The first answer comes from the core, without the person.
    static let longestSilence: TimeInterval = 15
    static let noteStays: TimeInterval = 8
    /// Somebody can still call the restart off for three minutes. Afterwards the computer is only slow, or it stays on.
    static let longestRestart: TimeInterval = 300

    public private(set) var host: AssistHost?
    public private(set) var note: AskNote?
    public private(set) var facts: AssistFacts?
    /// The other computer is about to restart and can then be reached under this number. Empty otherwise.
    public private(set) var comeBackNumber = ""
    private var noteSince: TimeInterval = 0

    public init() {}

    public var screens: [AssistScreen] { host?.screens ?? [] }
    /// Nobody needs a switch for a single screen.
    public var hasChoice: Bool { screens.count > 1 }

    /// Watching is enough for the facts, everything else needs control.
    public func canAsk(_ what: AssistWhat, hasControl: Bool) -> Bool {
        guard let host, note?.isOpen != true, comeBackNumber.isEmpty else { return false }
        switch what {
        case .host: return false
        case .info: return host.canInfo
        case .restart: return host.canRestart && hasControl
        case .elevate: return host.canElevate && !host.isElevated && hasControl
        }
    }

    public mutating func ask(_ what: AssistWhat, at now: TimeInterval) { set(AskNote(what: what, state: .sent), now) }

    public mutating func receive(_ assist: Assist, at now: TimeInterval) -> News? {
        switch assist {
        case .host(let next):
            host = next
            return .host(next)
        case .text(let text):
            return .text(text)
        case .answer(let answer):
            return take(answer, now)
        case .ask, .stroke, .screen:
            // The side that is helped has nothing to ask for.
            return nil
        }
    }

    private mutating func take(_ answer: AssistAnswer, _ now: TimeInterval) -> News? {
        if answer.what == .restart, answer.outcome == .failed, !comeBackNumber.isEmpty {
            // Somebody has called it off. This comes without a question.
            comeBackNumber = ""
            let next = AskNote(what: .restart, state: .failed)
            set(next, now)
            return .answered(next)
        }
        // Nobody restarts or shows anything that was not asked for from here.
        guard let asked = note, asked.what == answer.what, asked.isOpen else { return nil }
        let next = AskNote(what: answer.what, state: Self.state(of: answer))
        set(next, now)
        if answer.outcome == .done, answer.what == .info { facts = answer.facts }
        if answer.outcome == .done, answer.what == .restart, DeviceNumber.isComplete(answer.number) {
            comeBackNumber = DeviceNumber.digits(answer.number)
        }
        return .answered(next)
    }

    private static func state(of answer: AssistAnswer) -> AskNote.State {
        switch answer.outcome {
        case .waiting: return .waiting
        case .denied: return .denied
        case .busy: return .busy
        case .failed: return .failed
        case .unsupported: return .unsupported
        case .done: return answer.what == .info && answer.facts == nil ? .failed : .done
        }
    }

    private mutating func set(_ next: AskNote?, _ now: TimeInterval) {
        note = next
        noteSince = now
    }

    /// How long a note is worth reading.
    private func stays(_ note: AskNote) -> TimeInterval {
        note == AskNote(what: .restart, state: .done) && !comeBackNumber.isEmpty ? Self.longestRestart : Self.noteStays
    }

    /// Once a second: questions without an answer end, old notes go away.
    public mutating func tick(at now: TimeInterval) {
        guard let note else { return }
        let age = now - noteSince
        switch note.state {
        case .sent: if age >= Self.longestSilence { set(AskNote(what: note.what, state: .failed), now) }
        case .waiting: if age >= Self.longestQuestion { set(AskNote(what: note.what, state: .noReply), now) }
        default:
            guard age >= stays(note) else { return }
            if note.what == .restart { comeBackNumber = "" }
            set(nil, now)
        }
    }
}
