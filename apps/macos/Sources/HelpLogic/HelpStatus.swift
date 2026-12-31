/// What the core reports, unpacked from one number (selfremote_help_status).
public struct HelpStatus: Equatable, Sendable {
    public enum Phase: UInt64, Sendable { case ready, asking, running, over }
    public enum Network: UInt64, Sendable { case connecting, reachable, offline, refused }

    public var phase: Phase
    public var control: Bool
    public var interrupted: Bool
    public var network: Network
    public var requestId: UInt32

    // Bits 3 and 4 say whether files or the command line are open. Both stay closed in this program.
    public init(bits: UInt64) {
        phase = Phase(rawValue: bits & 3) ?? .over
        control = bits & 4 != 0
        interrupted = bits & 32 != 0
        network = Network(rawValue: (bits >> 8) & 3) ?? .connecting
        requestId = UInt32(truncatingIfNeeded: bits >> 32)
    }

    public static let over = HelpStatus(bits: Phase.over.rawValue)

    public var allowsInput: Bool { phase == .running && control }
}
