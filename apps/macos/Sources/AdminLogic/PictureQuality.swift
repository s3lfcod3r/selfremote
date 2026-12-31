/// What this side wishes for. 0 leaves it to the other computer.
public enum PictureQuality: String, CaseIterable, Sendable {
    case automatic, sharp, balanced, saving

    public var mode: UInt32 {
        switch self {
        case .automatic: return 0
        case .sharp: return 1
        case .balanced: return 2
        case .saving: return 3
        }
    }

    public var longEdge: UInt32 { [0, 2560, 1920, 1280][Int(mode)] }
    public var fps: UInt32 { [0, 60, 45, 30][Int(mode)] }
    public var kbps: UInt32 { [0, 8500, 3400, 1500][Int(mode)] }
}
