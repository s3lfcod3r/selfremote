import Foundation

/// What the other side can ask the person for, `host` only asks what this computer offers.
public enum AssistWhat: String, Codable, Sendable { case host, info, restart, elevate }

public enum AssistOutcome: String, Codable, Sendable { case waiting, denied, busy, done, failed, unsupported }

public struct AssistScreen: Codable, Equatable, Identifiable, Sendable {
    public var id: UInt32
    public var name: String
    public var width: UInt32
    public var height: UInt32
    public var isMain: Bool

    public init(id: UInt32, name: String, width: UInt32, height: UInt32, isMain: Bool) {
        self.id = id
        self.name = name
        self.width = width
        self.height = height
        self.isMain = isMain
    }
}

public struct AssistDisk: Codable, Equatable, Sendable {
    public var name: String
    public var totalBytes: UInt64
    public var freeBytes: UInt64

    public init(name: String, totalBytes: UInt64, freeBytes: UInt64) {
        self.name = name
        self.totalBytes = totalBytes
        self.freeBytes = freeBytes
    }
}

/// Facts about a computer. No names of users, no serial numbers.
public struct AssistFacts: Codable, Equatable, Sendable {
    public var system: String
    public var computer: String
    public var processor: String
    public var memoryBytes: UInt64
    public var memoryFreeBytes: UInt64
    public var disks: [AssistDisk]
    /// Seconds since the start of the computer.
    public var runningS: UInt64

    public init(system: String = "", computer: String = "", processor: String = "", memoryBytes: UInt64 = 0, memoryFreeBytes: UInt64 = 0,
                disks: [AssistDisk] = [], runningS: UInt64 = 0) {
        self.system = system
        self.computer = computer
        self.processor = processor
        self.memoryBytes = memoryBytes
        self.memoryFreeBytes = memoryFreeBytes
        self.disks = disks
        self.runningS = runningS
    }
}

/// What a computer that is helped can do.
public struct AssistHost: Equatable, Sendable {
    public var canChat = false
    public var canDraw = false
    public var canInfo = false
    public var canRestart = false
    public var canElevate = false
    public var isElevated = false
    public var screens: [AssistScreen] = []
    /// The one that is being shown.
    public var screen: UInt32 = 0
    /// Network cards that can wake this computer, only from an own computer.
    public var wakeMacs: [String] = []

    public init() {}
}

public struct AssistAnswer: Equatable, Sendable {
    public var what: AssistWhat
    public var outcome: AssistOutcome
    /// After a restart the computer comes back with this number.
    public var number: String
    public var facts: AssistFacts?

    public init(what: AssistWhat, outcome: AssistOutcome, number: String = "", facts: AssistFacts? = nil) {
        self.what = what
        self.outcome = outcome
        self.number = number
        self.facts = facts
    }
}

/// A part of a line: x, y, x, y … between 0 and 1 of the picture. The same id continues a line.
public struct AssistStroke: Equatable, Sendable {
    public static let mostPoints = 256
    public var id: UInt32
    public var points: [Float]
    public var isDone: Bool
    /// Takes everything off the screen.
    public var clears: Bool

    public init(id: UInt32, points: [Float] = [], isDone: Bool = false, clears: Bool = false) {
        self.id = id
        self.points = points
        self.isDone = isDone
        self.clears = clears
    }

    public static let clear = AssistStroke(id: 0, clears: true)
}

/// Chat, drawing, choice of a screen, and what the person is asked about separately.
/// The names are those of crates/selfremote-core/src/assist.rs.
public enum Assist: Equatable, Sendable {
    case host(AssistHost)
    case ask(AssistWhat)
    case answer(AssistAnswer)
    case text(String)
    case stroke(AssistStroke)
    case screen(UInt32)

    /// For the core. Nil when there is something in it that no number can say.
    public var json: String? {
        let encoder = JSONEncoder()
        encoder.keyEncodingStrategy = .convertToSnakeCase
        return (try? encoder.encode(Wire(self))).map { String(decoding: $0, as: UTF8.self) }
    }
}

extension Assist: Decodable {
    private struct Unknown: Error {}

    /// Needs a decoder with `convertFromSnakeCase`. Fails for a kind that this version does not know.
    public init(from decoder: any Decoder) throws {
        guard let assist = try Wire(from: decoder).assist else { throw Unknown() }
        self = assist
    }
}

/// All kinds in one, what does not belong to a kind stays away.
private struct Wire: Codable {
    var kind: String
    var canChat: Bool?
    var canDraw: Bool?
    var canInfo: Bool?
    var canRestart: Bool?
    var canElevate: Bool?
    var isElevated: Bool?
    var screens: [AssistScreen]?
    var screen: UInt32?
    var wakeMacs: [String]?
    var what: AssistWhat?
    var outcome: AssistOutcome?
    var number: String?
    var facts: AssistFacts?
    var text: String?
    var id: UInt32?
    var points: [Float]?
    var done: Bool?
    var clear: Bool?

    init(_ assist: Assist) {
        switch assist {
        case .host(let host):
            kind = "host"
            (canChat, canDraw, canInfo) = (host.canChat, host.canDraw, host.canInfo)
            (canRestart, canElevate, isElevated) = (host.canRestart, host.canElevate, host.isElevated)
            (screens, screen, wakeMacs) = (host.screens, host.screen, host.wakeMacs)
        case .ask(let what):
            kind = "ask"
            self.what = what
        case .answer(let answer):
            kind = "answer"
            (what, outcome, number, facts) = (answer.what, answer.outcome, answer.number, answer.facts)
        case .text(let text):
            kind = "text"
            self.text = text
        case .stroke(let stroke):
            kind = "stroke"
            (id, points, done, clear) = (stroke.id, stroke.points, stroke.isDone, stroke.clears)
        case .screen(let id):
            kind = "screen"
            self.id = id
        }
    }

    var assist: Assist? {
        switch kind {
        case "host": return .host(host)
        case "ask": return what.map(Assist.ask)
        case "answer":
            guard let what, let outcome else { return nil }
            return .answer(AssistAnswer(what: what, outcome: outcome, number: number ?? "", facts: facts))
        case "text": return text.map(Assist.text)
        case "stroke": return .stroke(AssistStroke(id: id ?? 0, points: points ?? [], isDone: done ?? false, clears: clear ?? false))
        case "screen": return id.map(Assist.screen)
        default: return nil
        }
    }

    private var host: AssistHost {
        var host = AssistHost()
        (host.canChat, host.canDraw, host.canInfo) = (canChat ?? false, canDraw ?? false, canInfo ?? false)
        (host.canRestart, host.canElevate, host.isElevated) = (canRestart ?? false, canElevate ?? false, isElevated ?? false)
        (host.screens, host.screen, host.wakeMacs) = (screens ?? [], screen ?? 0, wakeMacs ?? [])
        return host
    }
}
