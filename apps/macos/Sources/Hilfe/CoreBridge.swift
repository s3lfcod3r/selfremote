import CSelfRemoteCore
import Foundation
import HelpLogic

/// The core written in Rust. It decides who gets in; nothing here can go around it.
final class CoreBridge: @unchecked Sendable {
    /// `step` tells which part of the start failed: 1 the runtime, 2 closing files and command line, 3 the host.
    struct StartError: Error { let step: Int }

    typealias StatusHandler = @Sendable (String) -> Void
    typealias EventHandler = @Sendable (ControlEvent) -> Void

    private static let anyPort: UInt16 = 1 // The core picks a free one; 0 would switch the internet part off.
    private static let pinLength = 32
    // A folder that can never exist. Settings and files that somebody sends along have nowhere to go.
    private static let nowhere = "/dev/null"

    // Many callers may use the runtime at once, only the end waits for all of them.
    private let gate = UnsafeMutablePointer<pthread_rwlock_t>.allocate(capacity: 1)
    private var runtime: OpaquePointer?

    /// Once per start, before the first object. False when the core does not take the server.
    static func use(server: ServerBlock) -> Bool {
        guard selfremote_set_app_dirs(nowhere, nowhere) == 0 else { return false }
        selfremote_help_set_device_name(Host.current().localizedName ?? "Mac")
        return selfremote_help_set_server(server.address, server.root) == 1
    }

    init(onStatus: @escaping StatusHandler, onEvent: @escaping EventHandler) throws {
        pthread_rwlock_init(gate, nil)
        guard let runtime = selfremote_help_runtime_create() else { throw StartError(step: 1) }
        // Files and command line stay closed. A session without this answer must not begin.
        guard selfremote_set_remote_tool_policy(runtime, false, false, "") == 0 else {
            selfremote_runtime_destroy(runtime)
            throw StartError(step: 2)
        }
        // Never given back: a late call of the core must still find it. It is a few bytes per number.
        let handlers = Unmanaged.passRetained(Handlers(onStatus: onStatus, onEvent: onEvent)).toOpaque()
        var pin = [CChar](repeating: 0, count: Self.pinLength)
        let port = selfremote_start_host(runtime, Self.anyPort, &pin, Self.pinLength, receiveEvent, nil, receiveStatus, handlers)
        guard port != 0 else {
            selfremote_runtime_destroy(runtime)
            throw StartError(step: 3)
        }
        self.runtime = runtime
    }

    deinit {
        close()
        pthread_rwlock_destroy(gate)
        gate.deallocate()
    }

    private func use<Result>(_ otherwise: Result, _ work: (OpaquePointer) -> Result) -> Result {
        pthread_rwlock_rdlock(gate)
        defer { pthread_rwlock_unlock(gate) }
        return runtime.map(work) ?? otherwise
    }

    func stopHost() { use(()) { selfremote_stop_host($0) } }

    func close() {
        pthread_rwlock_wrlock(gate)
        let last = runtime
        runtime = nil
        pthread_rwlock_unlock(gate)
        if let last { selfremote_runtime_destroy(last) }
    }

    var status: HelpStatus { use(.over) { HelpStatus(bits: selfremote_help_status($0)) } }

    /// Nine digits, or empty while there is none.
    var number: String {
        struct Identity: Decodable { let device_code: String? }
        let json: Data? = use(nil) { runtime in
            guard let text = selfremote_get_identity_json(runtime) else { return nil }
            defer { selfremote_free_string(text) }
            return Data(bytes: text, count: strlen(text))
        }
        let code = json.flatMap { try? JSONDecoder().decode(Identity.self, from: $0) }?.device_code ?? ""
        return code.filter { $0.isASCII && $0.isNumber }
    }

    func answer(request: UInt32, allow: Bool, control: Bool) -> Bool {
        use(false) { selfremote_help_answer($0, request, !allow ? 0 : control ? 2 : 1) == 0 }
    }

    func setControl(_ isAllowed: Bool) { use(()) { _ = selfremote_help_set_control($0, isAllowed) } }

    /// The answer to the open question, or the wish to end a permission. False when there is no such question.
    func setTool(_ tool: HelpStatus.Tool, _ isAllowed: Bool) -> Bool {
        use(false) { selfremote_help_set_tool($0, tool.rawValue, isAllowed) == 0 }
    }

    @discardableResult
    func sendAssist(_ assist: Assist) -> Bool {
        guard let json = assist.json else { return false }
        return use(false) { selfremote_send_assist_json($0, json) == 0 }
    }

    func sendPicture(_ data: Data, isKey: Bool, isHevc: Bool, window: UInt32, timeUs: UInt64, width: UInt16, height: UInt16) {
        use(()) { runtime in
            data.withUnsafeBytes { bytes in
                _ = selfremote_send_video_frame(runtime, isHevc ? 2 : 1, isKey ? 1 : 0, window, timeUs, width, height,
                                                bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
            }
        }
    }

    func sendSound(_ data: Data, channels: Int, rate: Int, timeUs: UInt64) {
        let aac: UInt8 = 3
        use(()) { runtime in
            data.withUnsafeBytes { bytes in
                _ = selfremote_send_audio_frame(runtime, aac, 0, UInt8(channels), UInt32(rate), timeUs,
                                                bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
            }
        }
    }

    func sendCursor(_ kind: String) { use(()) { _ = selfremote_send_cursor_update($0, kind, nil, 0, 0, 0) } }

    func sendClipboard(_ text: String, hash: String) { use(()) { _ = selfremote_send_clipboard_text($0, hash, text) } }

    func sendWindows(_ json: String) { use(()) { _ = selfremote_send_window_topology_json($0, json) } }

    func sendApps(_ json: String) { use(()) { _ = selfremote_send_app_list_json($0, json) } }

    func report(streams: UInt32, fps: UInt32) {
        let (canSee, canControl) = (Permissions.canSeeScreen, Permissions.canControl)
        use(()) { _ = selfremote_update_host_diag_state($0, streams, fps, true, canSee, canControl) }
    }
}

private final class Handlers {
    let onStatus: CoreBridge.StatusHandler
    let onEvent: CoreBridge.EventHandler

    init(onStatus: @escaping CoreBridge.StatusHandler, onEvent: @escaping CoreBridge.EventHandler) {
        self.onStatus = onStatus
        self.onEvent = onEvent
    }
}

// Both come on threads of the core and must not call back into it.
private func receiveStatus(_ context: UnsafeMutableRawPointer?, _ text: UnsafePointer<CChar>?) {
    guard let context, let text else { return }
    Unmanaged<Handlers>.fromOpaque(context).takeUnretainedValue().onStatus(String(cString: text))
}

private func receiveEvent(_ context: UnsafeMutableRawPointer?, _ json: UnsafePointer<CChar>?) {
    guard let context, let json, let event = ControlEvent.decode(Data(bytes: json, count: strlen(json))) else { return }
    Unmanaged<Handlers>.fromOpaque(context).takeUnretainedValue().onEvent(event)
}
