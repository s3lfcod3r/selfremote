import CoreGraphics
import Foundation
import HelpLogic

/// Turns the way of the mouse into messages: what is new since the last one, in pieces the core takes.
public struct StrokePen: Sendable {
    public static let pause: TimeInterval = 0.04
    /// Less than a point on any screen, nobody sees it.
    private static let leastStep: CGFloat = 0.0004

    private var id: UInt32 = 0
    private var waiting: [CGPoint] = []
    private var last: CGPoint?
    private var count = 0
    public private(set) var isDown = false

    public init() {}

    /// The number of the line that is being drawn.
    public var line: UInt32 { id }

    /// `point` is a part of the picture, 0 to 1.
    public mutating func press(_ point: CGPoint) {
        id &+= 1
        (waiting, last, count, isDown) = ([], nil, 0, true)
        add(point)
    }

    /// True when the point belongs to the line.
    @discardableResult
    public mutating func move(_ point: CGPoint) -> Bool {
        guard isDown, let last, abs(point.x - last.x) >= Self.leastStep || abs(point.y - last.y) >= Self.leastStep else { return false }
        return add(point)
    }

    @discardableResult
    private mutating func add(_ point: CGPoint) -> Bool {
        guard count < StrokeBoard.mostPoints else { return false }
        count += 1
        last = point
        waiting.append(point)
        return true
    }

    /// What has to be sent now. Empty while the mouse rests.
    public mutating func take() -> [AssistStroke] {
        let points = waiting
        waiting = []
        return stride(from: 0, to: points.count, by: AssistStroke.mostPoints).map { start in
            let piece = points[start..<min(start + AssistStroke.mostPoints, points.count)]
            return AssistStroke(id: id, points: piece.flatMap { [Float($0.x), Float($0.y)] })
        }
    }

    /// The rest of the line, its last message ends it.
    public mutating func release() -> [AssistStroke] {
        guard isDown else { return [] }
        isDown = false
        var rest = take()
        if rest.isEmpty { rest = [AssistStroke(id: id)] }
        rest[rest.count - 1].isDone = true
        return rest
    }
}
