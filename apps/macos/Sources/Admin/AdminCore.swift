import AdminLogic
import CSelfRemoteCore
import Foundation
import HelpLogic

/// A packet with a picture as it came from the line.
struct PicturePacket: Sendable {
    let data: Data
    let isHevc: Bool
    let isKey: Bool
    let window: UInt32
    /// In points of the other screen.
    let screen: CGSize
}

/// What one connection reports. Everything comes on threads of the core.
struct LineHandlers: Sendable {
    var onNews: @Sendable (LineNews) -> Void
    var onEvent: @Sendable (AdminEvent) -> Void
    var onPicture: @Sendable (PicturePacket) -> Void
    var onSound: @Sendable (_ data: Data, _ codec: UInt8, _ flags: UInt8, _ channels: UInt8, _ rate: UInt32) -> Void
}

/// The core written in Rust, built without the part that lets others in. There is one for the whole run of the program.
final class AdminCore: @unchecked Sendable {
    static let wholeScreen: UInt32 = 0x7FFF_FF00
    private static let screenApp = "__openuu_full_desktop__"
    // A folder that can never exist: files that somebody sends without being asked have nowhere to go.
    private static let nowhere = "/dev/null"

    enum Unlock { case done, wrongFile, notSaved, broken }
    enum MouseKind: UInt8 { case move, down, up, drag }

    private let runtime: OpaquePointer

    /// Once per start, before the object. False when the core does not take the server.
    static func use(server: ServerBlock, folder: URL) -> Bool {
        selfremote_set_app_dirs(folder.path, nowhere) == 0 && selfremote_help_set_server(server.address, server.root) == 1
    }

    init?(folder: URL) {
        guard let runtime = selfremote_runtime_create_with_dir(Host.current().localizedName ?? "Mac", folder.path) else { return nil }
        self.runtime = runtime
        _ = selfremote_start_discovery(runtime)
    }

    // MARK: - This device

    private struct Identity: Decodable {
        let endpoint_id: String?
        let is_admin_device: Bool?
    }

    private var identity: Identity? {
        guard let text = selfremote_get_identity_json(runtime) else { return nil }
        defer { selfremote_free_string(text) }
        return try? JSONDecoder().decode(Identity.self, from: Data(bytes: text, count: strlen(text)))
    }

    /// What the owner of the server enters to unlock this program. Not secret.
    var deviceKey: String { identity?.endpoint_id ?? "" }
    var isUnlocked: Bool { identity?.is_admin_device ?? false }

    /// The core checks the signature of the server and keeps a genuine certificate.
    func unlock(file: URL) -> Unlock {
        switch selfremote_admin_enroll(runtime, file.path) {
        case 0: return .done
        case -2, -3: return .wrongFile
        case -4: return .notSaved
        default: return .broken
        }
    }

    // MARK: - Finding and connecting

    func probe(_ query: String, _ done: @escaping @Sendable (String) -> Void) {
        let context = Unmanaged.passRetained(ProbeHandler(done)).toOpaque()
        if selfremote_probe_devices_online(runtime, query, receiveProbe, context) != 0 {
            Unmanaged<ProbeHandler>.fromOpaque(context).release()
        }
    }

    /// Ends what was there before. False when the core does not even try.
    func connect(number: String, _ handlers: LineHandlers) -> Bool {
        // Never given back: a late call of the core must still find it. It is a few bytes per attempt.
        let context = Unmanaged.passRetained(LineBox(handlers)).toOpaque()
        _ = selfremote_set_audio_callback(runtime, receiveSound, context)
        return selfremote_connect_smart(runtime, number, 0, "", receiveEvent, receivePicture, receiveStatus, context) == 0
    }

    func disconnect() { selfremote_disconnect(runtime) }

    // MARK: - The session

    func startScreen() { _ = selfremote_start_remote_session(runtime, Self.screenApp, Self.wholeScreen) }
    func stopScreen() { _ = selfremote_stop_remote_session(runtime, Self.wholeScreen) }
    func requestApps() { _ = selfremote_request_app_list(runtime) }
    func askHostState() { _ = selfremote_ask_host_state(runtime) }
    func requestKey(window: UInt32) { _ = selfremote_request_keyframe(runtime, window) }
    func setSound(_ isOn: Bool) { _ = selfremote_send_audio_control(runtime, isOn, false) }

    func setQuality(_ quality: PictureQuality, isHevc: Bool) {
        _ = selfremote_send_stream_quality(runtime, quality.mode, quality.longEdge, quality.fps, quality.kbps, isHevc, !isHevc)
    }

    func mouse(_ kind: MouseKind, at point: CGPoint, window: UInt32, button: UInt32, clicks: UInt32, held: KeyPlan.Modifiers) {
        _ = selfremote_send_mouse_event(runtime, window, Float(point.x), Float(point.y), kind.rawValue, button, clicks, held.rawValue)
    }

    func scroll(at point: CGPoint, window: UInt32, dx: Double, dy: Double, isPrecise: Bool, held: KeyPlan.Modifiers) {
        _ = selfremote_send_scroll_event(runtime, window, Float(point.x), Float(point.y), Float(dx), Float(dy), isPrecise, held.rawValue)
    }

    func key(_ stroke: KeyPlan.Stroke, isDown: Bool, isRepeat: Bool, window: UInt32) {
        _ = selfremote_send_key_event(runtime, window, stroke.key, isDown, isRepeat, stroke.modifiers.rawValue)
    }

    func text(_ text: String, window: UInt32) { _ = selfremote_send_text_commit(runtime, window, text) }
    func clipboard(_ text: String, hash: String) { _ = selfremote_send_clipboard_text(runtime, hash, text) }

    // MARK: - Chat, drawing, questions

    /// False when there is no line.
    @discardableResult
    func sendAssist(_ assist: Assist) -> Bool {
        guard let json = assist.json else { return false }
        return selfremote_send_assist_json(runtime, json) == 0
    }

    /// True when the call has left this Mac. Nobody answers it.
    static func wake(_ mac: String) -> Bool { selfremote_wake(mac) == 0 }

    // MARK: - Files and command line

    func askFiles(_ request: [String: Any]) -> Bool {
        guard let data = try? JSONSerialization.data(withJSONObject: request) else { return false }
        return selfremote_fs_request_json(runtime, String(decoding: data, as: UTF8.self)) == 0
    }

    func upload(id: String, from local: String, to remote: String) -> Bool { selfremote_fs_upload_file(runtime, id, local, remote, 0) == 0 }

    func download(id: String, request: UInt64, from remote: String, to local: String) -> Bool {
        selfremote_fs_download_file(runtime, request, id, remote, local, 0) == 0
    }

    func cancelTransfer(id: String) { _ = selfremote_fs_cancel_transfer(runtime, id) }

    func openTerminal(id: UInt32, cols: Int, rows: Int) -> Bool {
        selfremote_term_open(runtime, id, UInt32(cols), UInt32(rows), "", "") == 0
    }

    func writeTerminal(id: UInt32, _ text: String) {
        let bytes = Array(text.utf8)
        _ = bytes.withUnsafeBufferPointer { selfremote_term_write(runtime, id, $0.baseAddress, $0.count) }
    }

    func resizeTerminal(id: UInt32, cols: Int, rows: Int) { _ = selfremote_term_resize(runtime, id, UInt32(cols), UInt32(rows)) }
    func closeTerminal(id: UInt32) { _ = selfremote_term_close(runtime, id) }
    /// The other side only goes on when this one has shown what came before.
    func creditTerminal(id: UInt32, bytes: Int) { _ = selfremote_term_send_credit(runtime, id, UInt32(bytes)) }
}

private final class ProbeHandler: Sendable {
    let done: @Sendable (String) -> Void
    init(_ done: @escaping @Sendable (String) -> Void) { self.done = done }
}

private final class LineBox: Sendable {
    let handlers: LineHandlers
    init(_ handlers: LineHandlers) { self.handlers = handlers }

    static func of(_ context: UnsafeMutableRawPointer) -> LineHandlers { Unmanaged<LineBox>.fromOpaque(context).takeUnretainedValue().handlers }
}

// All of these come on threads of the core. The memory they point to is gone afterwards.

private func receiveProbe(_ context: UnsafeMutableRawPointer?, _ text: UnsafePointer<CChar>?) {
    guard let context, let text else { return }
    Unmanaged<ProbeHandler>.fromOpaque(context).takeRetainedValue().done(String(cString: text))
}

private func receiveStatus(_ context: UnsafeMutableRawPointer?, _ text: UnsafePointer<CChar>?) {
    guard let context, let text else { return }
    LineBox.of(context).onNews(LineNews(String(cString: text)))
}

private func receiveEvent(_ context: UnsafeMutableRawPointer?, _ json: UnsafePointer<CChar>?) {
    guard let context, let json, let event = AdminEvent.decode(Data(bytes: json, count: strlen(json))) else { return }
    LineBox.of(context).onEvent(event)
}

private func receivePicture(_ context: UnsafeMutableRawPointer?, _ codec: UInt8, _ flags: UInt8, _ window: UInt32, _ timeUs: UInt64,
                            _ width: UInt16, _ height: UInt16, _ data: UnsafePointer<UInt8>?, _ length: Int) {
    guard let context, let data, length > 0, codec == 1 || codec == 2 else { return }
    LineBox.of(context).onPicture(PicturePacket(
        data: Data(bytes: data, count: length), isHevc: codec == 2, isKey: flags & 1 != 0, window: window,
        // The header counts two for every point.
        screen: CGSize(width: Double(width) / 2, height: Double(height) / 2)))
}

private func receiveSound(_ context: UnsafeMutableRawPointer?, _ codec: UInt8, _ flags: UInt8, _ channels: UInt8, _ rate: UInt32,
                          _ timeUs: UInt64, _ data: UnsafePointer<UInt8>?, _ length: Int) {
    guard let context, let data, length > 0 else { return }
    LineBox.of(context).onSound(Data(bytes: data, count: length), codec, flags, channels, rate)
}
