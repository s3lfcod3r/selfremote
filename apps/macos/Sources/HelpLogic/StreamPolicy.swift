import Foundation

public enum LinkTier: Sendable {
    case lan, direct, relay

    public init(mode: String?) {
        switch mode {
        case "wan_relay": self = .relay
        case "wan_direct": self = .direct
        default: self = .lan
        }
    }
}

/// What the viewer has chosen. 0 means "no wish".
public struct ClientQuality: Equatable, Sendable {
    public var mode = 0
    public var maxLongEdge = 0
    public var maxFps = 0
    public var maxKbps = 0
    public var wantsHevc = false

    public init() {}

    public init(event: ControlEvent) {
        mode = event.qualityMode ?? 0
        maxLongEdge = max(0, event.maxLongEdge ?? 0)
        maxFps = max(0, event.maxFps ?? 0)
        maxKbps = min(100_000, max(0, event.maxBitrateKbps ?? 0))
        wantsHevc = (event.preferHevc ?? false) && !(event.hevcUnsupported ?? false)
    }
}

/// What the relay can carry right now.
public struct RelayBudget: Equatable, Sendable {
    public var maxLongEdge: Int
    public var maxFps: Int
    public var maxKbps: Int

    /// Zeros take the limit away.
    public init?(event: ControlEvent) {
        guard let edge = event.maxLongEdge, let fps = event.maxFps, let kbps = event.maxBitrateKbps,
              edge > 0, fps > 0, kbps > 0 else { return nil }
        maxLongEdge = min(edge, 65_534)
        maxFps = min(fps, 60)
        maxKbps = min(kbps, 9_500)
    }
}

public struct StreamConditions: Equatable, Sendable {
    public var tier = LinkTier.lan
    public var rttMs = 0
    public var quality = ClientQuality()
    public var budget: RelayBudget?
    /// 0 is fine, higher means that pictures did not get through lately.
    public var congestion = 0

    public init() {}

    /// The budget only counts on the way it was measured on.
    var activeBudget: RelayBudget? { tier == .relay ? budget : nil }
    public var maxCongestion: Int { activeBudget != nil ? 0 : tier == .relay ? 3 : 2 }
}

public struct StreamPlan: Equatable, Sendable {
    public var width: Int
    public var height: Int
    public var fps: Int
    public var bitrate: Int
    public var peakBytesPerSecond: Int
    public var isHevc: Bool
}

/// Size, pictures per second and bit rate for a line. The same numbers as in the Windows program.
public enum StreamPolicy {
    public static func plan(screenWidth: Int, screenHeight: Int, _ now: StreamConditions) -> StreamPlan {
        let (width, height) = size(screenWidth, screenHeight, longEdge: longEdge(now))
        let fps = pictures(now)
        let bitrate = rate(pixels: width * height, fps: fps, now)
        var peak = Double(bitrate) / 8 * (now.tier == .relay ? 1.15 : 1.6)
        if let budget = now.activeBudget { peak = min(peak, Double(budget.maxKbps * 125)) }
        return StreamPlan(width: width, height: height, fps: fps, bitrate: bitrate,
                          peakBytesPerSecond: max(12_500, Int(peak)), isHevc: now.quality.wantsHevc)
    }

    private static func size(_ width: Int, _ height: Int, longEdge: Int) -> (Int, Int) {
        let scale = min(1, Double(longEdge) / Double(max(width, height, 1)))
        let even = { (length: Int) in max(64, Int((Double(length) * scale).rounded()) & ~1) }
        return (even(width), even(height))
    }

    private static func longEdge(_ now: StreamConditions) -> Int {
        let (rtt, level) = (now.rttMs, now.congestion)
        var edge: Int = switch now.tier {
        case .lan: 3200
        case .direct: rtt >= 140 || level >= 2 ? 1280 : rtt >= 65 || level == 1 ? 1600 : 2560
        case .relay: rtt >= 260 || level >= 2 ? 1280 : rtt >= 160 || level == 1 ? 1600 : 1920
        }
        switch now.quality.mode {
        case 1, 5, 6: edge = max(edge, now.tier == .lan ? 3200 : 2560)
        case 2: edge = min(edge, 1920)
        case 3: edge = min(edge, 1280)
        case 4: edge = min(edge, 960)
        default: edge = level >= 2 ? min(edge, 1280) : level == 1 ? min(edge, 1600) : edge
        }
        if now.quality.maxLongEdge > 0 { edge = min(edge, max(640, now.quality.maxLongEdge)) }
        if let budget = now.activeBudget { edge = min(edge, max(64, budget.maxLongEdge)) }
        return edge
    }

    private static func pictures(_ now: StreamConditions) -> Int {
        let (rtt, level) = (now.rttMs, now.congestion)
        var fps: Int = switch now.tier {
        case .lan: level >= 1 ? 30 : 60
        case .direct: rtt >= 95 || level >= 1 ? 30 : 45
        case .relay: rtt >= 250 || level >= 2 ? 18 : rtt >= 160 || level >= 1 ? 22 : rtt >= 110 ? 26 : 30
        }
        switch now.quality.mode {
        case 1, 5, 6: break
        case 2: fps = min(fps, 45)
        case 3: fps = min(fps, 30)
        case 4: fps = min(fps, 24)
        default: fps = level >= 2 ? min(fps, 24) : fps
        }
        if now.quality.maxFps > 0 { fps = min(fps, max(15, now.quality.maxFps)) }
        if let budget = now.activeBudget { fps = min(fps, max(1, budget.maxFps)) }
        return fps
    }

    private static func rate(pixels: Int, fps: Int, _ now: StreamConditions) -> Int {
        let area = Double(pixels)
        let share = 0.25 + 0.75 * Double(min(60, max(20, fps))) / 60
        var bits: Double = switch now.tier {
        case .lan: max(4_000_000, min(16_000_000, max(6_000_000, area * 4.2)) * share)
        case .direct: max(1_800_000, min(6_500_000, max(2_400_000, area * 2.1)) * share)
        case .relay: min(9_500_000, max(1_500_000, area * 2.1))
        }
        switch now.quality.mode {
        case 1, 5, 6:
            let most: Double = now.tier == .lan ? 16_000_000 : now.tier == .direct ? 10_000_000 : 9_500_000
            bits = min(most, max(bits, area * (now.tier == .lan ? 4.2 : 2.3) * share))
        case 2: bits = min(bits, 3_600_000, max(1_200_000, area * 1.85 * share))
        case 3: bits = min(bits, 1_750_000, max(750_000, area * 1.25 * share))
        case 4: bits = min(bits, 920_000, max(450_000, area * 0.9 * share))
        default: if now.activeBudget == nil { bits = min(bits, slowLineLimit(now)) }
        }
        let cut = [1, 0.78, 0.58, 0.42]
        bits *= cut[min(cut.count - 1, max(0, now.congestion))]
        if now.quality.maxKbps > 0 { bits = min(bits, Double(max(350, now.quality.maxKbps) * 1000)) }
        bits = max(now.tier == .relay ? 280_000 : 350_000, bits)
        // Last, because more than this only fills the queue of the relay.
        if let budget = now.activeBudget { bits = min(bits, Double(budget.maxKbps * 1000)) }
        return max(100_000, Int(bits))
    }

    private static func slowLineLimit(_ now: StreamConditions) -> Double {
        guard now.tier == .relay else { return now.rttMs >= 160 ? 1_800_000 : .infinity }
        return now.rttMs >= 260 ? 1_200_000 : now.rttMs >= 180 ? 2_500_000 : now.rttMs >= 120 ? 5_000_000 : 9_500_000
    }
}
