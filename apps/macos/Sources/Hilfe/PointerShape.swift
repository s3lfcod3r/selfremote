import AppKit

/// Tells the other side how the pointer looks, by the names the viewers know.
@MainActor
final class PointerShape {
    private static let interval = 0.12
    private let known: [(name: String, picture: Data?)]
    private let onChange: (String) -> Void
    private var timer: Timer?
    private var last = ""

    init(onChange: @escaping (String) -> Void) {
        self.onChange = onChange
        let cursors: [(String, NSCursor)] = [
            ("arrow", .arrow), ("ibeam", .iBeam), ("pointing_hand", .pointingHand), ("resize_lr", .resizeLeftRight),
            ("resize_ud", .resizeUpDown), ("open_hand", .openHand), ("closed_hand", .closedHand), ("crosshair", .crosshair),
        ]
        known = cursors.map { ($0.0, $0.1.image.tiffRepresentation) }
    }

    func start() {
        guard timer == nil else { return }
        last = ""
        timer = Timer.scheduledTimer(withTimeInterval: Self.interval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.look() }
        }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
    }

    private func look() {
        let picture = NSCursor.currentSystem?.image.tiffRepresentation
        let name = known.first { $0.picture != nil && $0.picture == picture }?.name ?? "arrow"
        guard name != last else { return }
        last = name
        onChange(name)
    }
}
