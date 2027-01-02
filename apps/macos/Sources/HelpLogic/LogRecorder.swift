import Foundation

/// What may stand in the log a person can save. Only words from this file and numbers: there is no way to hand over
/// a text, so names, addresses and messages of the system cannot get in by accident.
public enum LogEvent: Equatable, Sendable {
    public enum Answer: String, Sendable { case no, view, control }
    /// `helper` is the other side, in a browser or in the admin program. The admin program says `lost` when the line or the other side is gone.
    public enum Ending: String, Sendable { case person, menu, helper, timeout, lost }
    public enum Problem: String, Sendable {
        case noServer = "no-server", serverRefused = "server-refused", core
        case screenPermission = "screen-permission", accessibility
        case captureList = "capture-list", captureStart = "capture-start", captureStopped = "capture-stopped"
        case encoder, sound, save
        // Only the admin program: the certificate, its folder, reaching the other computer, the picture from there.
        case key, storage, connect, noAnswer = "no-answer", rateLimit = "rate-limit", decoder
    }
    /// What the other person has to allow first.
    public enum Tool: String, Sendable { case files, terminal, info, restart, elevate }
    public enum ToolState: String, Sendable { case asked, on, off }

    case start
    case newNumber
    case server(HelpStatus.Network)
    case asked
    case answered(Answer)
    case control(Bool)
    case interrupted(Bool)
    case way(LinkTier)
    case capture(Bool)
    case picture(fps: Int, width: Int, height: Int, kbps: Int, rtt: Int)
    case ended(Ending)
    // The side that helps.
    case keySaved
    case connecting
    case connected
    case tool(Tool, ToolState)
    case problem(Problem, code: Int)

    var line: String {
        switch self {
        case .start: return "start"
        case .newNumber: return "new-number"
        case .server(let state):
            switch state {
            case .connecting: return "server connecting"
            case .reachable: return "server reachable"
            case .offline: return "server offline"
            case .refused: return "server refused"
            }
        case .asked: return "asked"
        case .answered(let answer): return "answered \(answer.rawValue)"
        case .control(let isOn): return isOn ? "control on" : "control off"
        case .interrupted(let isSo): return isSo ? "interrupted" : "resumed"
        case .way(let tier):
            switch tier {
            case .lan: return "way lan"
            case .direct: return "way direct"
            case .relay: return "way relay"
            }
        case .capture(let isOn): return isOn ? "capture on" : "capture off"
        case .picture(let fps, let width, let height, let kbps, let rtt):
            return "picture fps=\(Self.cut(fps, 999)) size=\(Self.cut(width, 99_999))x\(Self.cut(height, 99_999)) "
                + "kbps=\(Self.cut(kbps, 999_999)) rtt=\(Self.cut(rtt, 99_999))"
        case .ended(let ending): return "ended by=\(ending.rawValue)"
        case .keySaved: return "key saved"
        case .connecting: return "connecting"
        case .connected: return "connected"
        case .tool(let tool, let state): return "\(tool.rawValue) \(state.rawValue)"
        case .problem(let kind, let code): return "problem \(kind.rawValue) code=\(Self.safe(code: code))"
        }
    }

    private static func cut(_ value: Int, _ most: Int) -> Int { min(most, max(0, value)) }

    /// Codes of the system have few digits or ten. Nine could be the number of this computer.
    private static func safe(code: Int) -> Int {
        guard let code = Int32(exactly: code) else { return 0 }
        return (100_000_000...999_999_999).contains(code.magnitude) ? 0 : Int(code)
    }
}

/// The first lines of the file.
public struct LogHeader: Sendable {
    /// Both programs for the Mac. Another word does not get into the file.
    static let programs = ["help-mac", "admin-mac"]

    private let program: String
    private let version: String
    private let system: String
    private let language: String

    /// `version` comes out of a file that anybody could have changed: only three short numbers are taken.
    public init(program: String = "help-mac", version: String, system: OperatingSystemVersion, language: String) {
        self.program = Self.known(program)
        let parts = version.split(separator: ".", omittingEmptySubsequences: false)
        let isPlain = parts.count == 3 && parts.allSatisfy { part in
            (1...4).contains(part.utf8.count) && part.utf8.allSatisfy { (48...57).contains($0) }
        }
        self.version = isPlain ? version : "0"
        #if arch(arm64)
        let chip = "arm64"
        #else
        let chip = "x64"
        #endif
        self.system = "macOS \(system.majorVersion).\(system.minorVersion).\(system.patchVersion) \(chip)"
        self.language = Languages.choose([language])
    }

    static func known(_ program: String) -> String { programs.contains(program) ? program : programs[0] }

    func text(savedAt date: Date, _ zone: TimeZone) -> String {
        """
        SelfRemote log 1
        program: \(program) \(version)
        system: \(system)
        language: \(language)
        saved: \(LogRecorder.stamp(date, "yyyy-MM-dd'T'HH:mm:ssxxx", zone))
        ---

        """
    }
}

/// Keeps the last lines in memory. Nothing is written to the disk or sent from here. Any thread.
public final class LogRecorder: @unchecked Sendable {
    public static let shared = LogRecorder()
    public static let mostLines = 2000
    private static let problemPause = 5.0

    private let lock = NSLock()
    private let clock: @Sendable () -> Date
    private let zone: TimeZone
    private var lines: [(at: Date, event: LogEvent)] = []
    private var lastProblems: [String: Date] = [:]

    public init(zone: TimeZone = .current, clock: @escaping @Sendable () -> Date = { Date() }) {
        self.zone = zone
        self.clock = clock
    }

    public func note(_ event: LogEvent) {
        let now = clock()
        lock.lock()
        defer { lock.unlock() }
        if case .problem = event {
            // Something that fails with every picture must not push everything else out.
            if let last = lastProblems[event.line], abs(now.timeIntervalSince(last)) < Self.problemPause { return }
            lastProblems[event.line] = now
        }
        lines.append((now, event))
        if lines.count > Self.mostLines { lines.removeFirst(lines.count - Self.mostLines) }
    }

    public func text(_ header: LogHeader) -> String {
        lock.lock()
        let kept = lines
        lock.unlock()
        let format = Self.format("yyyy-MM-dd HH:mm:ss.SSS", zone)
        return header.text(savedAt: clock(), zone) + kept.map { "\(format.string(from: $0.at)) \($0.event.line)\n" }.joined()
    }

    public func fileName(program: String = "help-mac") -> String {
        "SelfRemote-Protokoll-\(LogHeader.known(program))-\(Self.stamp(clock(), "yyyy-MM-dd-HHmm", zone)).txt"
    }

    public static func stamp(_ date: Date, _ pattern: String, _ zone: TimeZone) -> String { format(pattern, zone).string(from: date) }

    private static func format(_ pattern: String, _ zone: TimeZone) -> DateFormatter {
        let format = DateFormatter()
        // Always the same digits and calendar, whatever this computer is set to.
        format.locale = Locale(identifier: "en_US_POSIX")
        format.timeZone = zone
        format.dateFormat = pattern
        return format
    }
}
