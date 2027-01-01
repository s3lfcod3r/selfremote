import Foundation

/// A message from the other side, as the core hands it over in JSON.
public struct ControlEvent: Decodable, Sendable {
    public var type: String
    public var windowId: UInt32?
    public var bundleId: String?

    public var x: Double?
    public var y: Double?
    public var eventType: Int?
    public var button: Int?
    public var clickCount: Int?
    public var modifiers: UInt32?

    public var deltaX: Double?
    public var deltaY: Double?
    public var isContinuous: Bool?

    public var keyCode: UInt32?
    public var isDown: Bool?
    public var isRepeat: Bool?
    public var text: String?

    public var qualityMode: Int?
    public var maxLongEdge: Int?
    public var maxFps: Int?
    public var maxBitrateKbps: Int?
    public var preferHevc: Bool?
    public var hevcUnsupported: Bool?
    public var linkMode: String?
    public var rttMs: Int?
    public var audioEnabled: Bool?
    public var clipKind: Int?
    public var assist: Assist?

    public static func decode(_ json: Data) -> ControlEvent? {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(ControlEvent.self, from: json)
    }
}
