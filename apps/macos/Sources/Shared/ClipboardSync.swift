import AppKit
import CryptoKit

/// Text goes both ways while control is allowed. What was copied before that stays private.
@MainActor
public final class ClipboardSync {
    private static let interval = 0.5
    private static let mostBytes = 1024 * 1024
    // Password managers mark what nobody else should see.
    private static let secret = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"].map { NSPasteboard.PasteboardType($0) }

    private let onText: (_ text: String, _ hash: String) -> Void
    private let clipboard = NSPasteboard.general
    private var timer: Timer?
    private var seen = 0

    public init(onText: @escaping (_ text: String, _ hash: String) -> Void) { self.onText = onText }

    public func start() {
        guard timer == nil else { return }
        seen = clipboard.changeCount
        timer = Timer.scheduledTimer(withTimeInterval: Self.interval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.look() }
        }
    }

    public func stop() {
        timer?.invalidate()
        timer = nil
    }

    public func take(_ text: String) {
        guard timer != nil, !text.isEmpty, text.utf8.count <= Self.mostBytes else { return }
        clipboard.clearContents()
        clipboard.setString(text, forType: .string)
        // Do not send it back.
        seen = clipboard.changeCount
    }

    /// For "paste": the other side gets the text now, also one that was copied before the session.
    public func offer() {
        seen = clipboard.changeCount
        guard let text = clipboard.string(forType: .string), !text.isEmpty, text.utf8.count <= Self.mostBytes else { return }
        send(text)
    }

    private func look() {
        guard clipboard.changeCount != seen else { return }
        seen = clipboard.changeCount
        let types = clipboard.types ?? []
        guard !types.contains(where: { Self.secret.contains($0) }), let text = clipboard.string(forType: .string),
              !text.isEmpty, text.utf8.count <= Self.mostBytes else { return }
        send(text)
    }

    private func send(_ text: String) {
        onText(text, SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined())
    }
}
