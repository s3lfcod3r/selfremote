import CoreGraphics
import HelpLogic

/// The line both sides see: teal, with a thin dark edge so that it shows on every background.
public enum StrokeDrawing {
    private static let width: CGFloat = 5
    private static let edge: CGFloat = 1.5
    private static let dot: CGFloat = 7
    private static let colour = CGColor(srgbRed: 0x2D / 255, green: 0xD4 / 255, blue: 0xBF / 255, alpha: 1)
    private static let edgeColour = CGColor(srgbRed: 0.02, green: 0.07, blue: 0.06, alpha: 0.75)

    /// `area` is the picture in a view that counts from its top left corner.
    public static func draw(_ lines: [StrokeBoard.Line], in area: CGRect, _ context: CGContext) {
        for line in lines where line.opacity > 0 {
            let points = line.points.map { CGPoint(x: area.minX + $0.x * area.width, y: area.minY + $0.y * area.height) }
            guard let box = extent(of: points) else { continue }
            context.saveGState()
            // The layer is only as large as the line, not as the whole screen.
            context.clip(to: box)
            context.setAlpha(line.opacity)
            // Edge and line fade together, not one through the other.
            context.beginTransparencyLayer(auxiliaryInfo: nil)
            draw(points, context)
            context.endTransparencyLayer()
            context.restoreGState()
        }
    }

    private static func extent(of points: [CGPoint]) -> CGRect? {
        guard let first = points.first else { return nil }
        let (xs, ys) = (points.map(\.x), points.map(\.y))
        let corner = CGPoint(x: xs.min() ?? first.x, y: ys.min() ?? first.y)
        let size = CGSize(width: (xs.max() ?? first.x) - corner.x, height: (ys.max() ?? first.y) - corner.y)
        let room = dot + edge + 1
        return CGRect(origin: corner, size: size).insetBy(dx: -room, dy: -room)
    }

    private static func draw(_ points: [CGPoint], _ context: CGContext) {
        guard let first = points.first else { return }
        guard points.contains(where: { $0 != first }) else { return drawDot(at: first, context) }
        context.setLineCap(.round)
        context.setLineJoin(.round)
        for (paint, thickness) in [(edgeColour, width + 2 * edge), (colour, width)] {
            context.addLines(between: points)
            context.setStrokeColor(paint)
            context.setLineWidth(thickness)
            context.strokePath()
        }
    }

    private static func drawDot(at point: CGPoint, _ context: CGContext) {
        for (paint, radius) in [(edgeColour, dot + edge), (colour, dot)] {
            context.setFillColor(paint)
            context.fillEllipse(in: CGRect(x: point.x - radius, y: point.y - radius, width: 2 * radius, height: 2 * radius))
        }
    }
}
