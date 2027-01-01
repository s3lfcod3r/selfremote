/// What the core reports, unpacked from one number (selfremote_help_status).
public struct HelpStatus: Equatable, Sendable {
    public enum Phase: UInt64, Sendable { case ready, asking, running, over }
    public enum Network: UInt64, Sendable { case connecting, reachable, offline, refused }
    /// What the person can be asked about during a session. The numbers are those of selfremote_help_set_tool.
    public enum Tool: UInt8, Sendable { case files = 1, terminal, info, restart, elevate }

    public var phase: Phase
    public var control: Bool
    public var interrupted: Bool
    public var network: Network
    public var requestId: UInt32
    /// The open question.
    public var question: Tool?
    public var infoAllowed: Bool
    public var elevateAllowed: Bool

    // Bits 3 and 4 say whether files or the command line are open. Both stay closed in this program.
    public init(bits: UInt64) {
        phase = Phase(rawValue: bits & 3) ?? .over
        control = bits & 4 != 0
        interrupted = bits & 32 != 0
        network = Network(rawValue: (bits >> 8) & 3) ?? .connecting
        requestId = UInt32(truncatingIfNeeded: bits >> 32)
        question = Tool(rawValue: UInt8((bits >> 10) & 7))
        infoAllowed = bits & 1 << 13 != 0
        elevateAllowed = bits & 1 << 14 != 0
    }

    public static let over = HelpStatus(bits: Phase.over.rawValue)

    public var allowsInput: Bool { phase == .running && control }
}
