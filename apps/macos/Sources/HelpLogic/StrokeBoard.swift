import CoreGraphics
import Foundation

/// The lines the other side draws on this screen. They fade a while after their end.
public struct StrokeBoard: Sendable {
    public struct Line: Equatable, Sendable {
        /// Parts of the screen, from its top left corner.
        public var points: [CGPoint]
        public var opacity: Double
    }

    private struct Stroke: Sendable {
        let id: UInt32
        var points: [CGPoint] = []
        var isDone = false
        var news: TimeInterval
    }

    public static let mostStrokes = 200
    public static let mostPoints = 4000
    static let fadesFor: TimeInterval = 0.5
    /// A line whose end got lost must not stay forever.
    static let longestPause: TimeInterval = 30

    private let staysFor: TimeInterval
    private var strokes: [Stroke] = []

    public init(staysFor: TimeInterval = 6) { self.staysFor = staysFor }

    public var isEmpty: Bool { strokes.isEmpty }

    public mutating func clear() { strokes.removeAll() }

    public mutating func receive(_ stroke: AssistStroke, at now: TimeInterval) {
        guard !stroke.clears else { return clear() }
        let points = Self.points(stroke.points)
        // A line that has ended stays as it is; the same id begins a new one.
        guard let at = strokes.lastIndex(where: { $0.id == stroke.id && !$0.isDone }) else {
            guard !points.isEmpty else { return }
            strokes.append(Stroke(id: stroke.id, points: points, isDone: stroke.isDone, news: now))
            if strokes.count > Self.mostStrokes { strokes.removeFirst(strokes.count - Self.mostStrokes) }
            return
        }
        strokes[at].points.append(contentsOf: points.prefix(Self.mostPoints - strokes[at].points.count))
        strokes[at].isDone = stroke.isDone
        strokes[at].news = now
    }

    /// What is to be seen now. Lines that are over are forgotten.
    public mutating func lines(at now: TimeInterval) -> [Line] {
        strokes.removeAll { now - $0.news >= ($0.isDone ? staysFor + Self.fadesFor : Self.longestPause) }
        return strokes.map { stroke in
            let over = now - stroke.news - staysFor
            return Line(points: stroke.points, opacity: stroke.isDone && over > 0 ? 1 - over / Self.fadesFor : 1)
        }
    }

    private static func points(_ values: [Float]) -> [CGPoint] {
        guard values.count % 2 == 0, values.allSatisfy(\.isFinite) else { return [] }
        let part = { (value: Float) in CGFloat(min(1, max(0, value))) }
        return stride(from: 0, to: min(values.count, AssistStroke.mostPoints * 2), by: 2).map {
            CGPoint(x: part(values[$0]), y: part(values[$0 + 1]))
        }
    }
}
