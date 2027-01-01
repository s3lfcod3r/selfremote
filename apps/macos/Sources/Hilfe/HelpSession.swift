import AppKit
import HelpLogic
import HelpMedia
import SelfLook

/// One number and at most one help session. The core refuses everything until `answer` said yes;
/// this class only carries the picture, sound and input. A new number needs a new object.
@MainActor
final class HelpSession {
    private nonisolated static let screenWindow: UInt32 = 0x7FFF_FF00
    private nonisolated static let screenApp = "__openuu_full_desktop__"
    private static let callbackGrace = 2.0
    private static let mostFps: UInt32 = 60

    /// Set when the person ends the recording in the menu bar.
    var onStoppedByPerson: (() -> Void)?

    // They exist from the end of init on; their callbacks need this object first.
    private var bridge: CoreBridge!
    private var screen: ScreenStream!
    private var input: InputInjector!
    private var clipboard: ClipboardSync!
    private var pointer: PointerShape!
    private var assist: HelpAssist!
    private let awake = KeepAwake(reason: Texts.awakeReason)
    private var screenObserver: (any NSObjectProtocol)?
    private var isStopped = false
    private var knownWay: LinkTier?

    init() throws {
        let relay = EventRelay()
        let bridge = try CoreBridge(
            onStatus: { [weak self] message in
                DispatchQueue.main.async { [weak self] in self?.handle(status: message) }
            },
            onEvent: { event in relay.receive(event) }
        )
        self.bridge = bridge

        let screen = ScreenStream(
            onPicture: { [weak bridge] picture in
                bridge?.sendPicture(picture.data, isKey: picture.isKey, isHevc: picture.isHevc, window: Self.screenWindow,
                                    timeUs: picture.timeUs, width: picture.width, height: picture.height)
            },
            onSound: { [weak bridge] data, timeUs in
                bridge?.sendSound(data, channels: SoundEncoder.channels, rate: SoundEncoder.sampleRate, timeUs: timeUs)
            },
            onScreen: { [weak self] display, size in
                DispatchQueue.main.async { [weak self] in
                    self?.assist.recorded(display)
                    self?.describeScreen(size)
                }
            },
            onStoppedByPerson: { [weak self] in
                DispatchQueue.main.async { [weak self] in self?.onStoppedByPerson?() }
            }
        )
        self.screen = screen
        let input = InputInjector(
            isAllowed: { [weak bridge] in bridge?.status.allowsInput == true && Permissions.canControl },
            onPointer: { [weak screen] in screen?.noteRemotePointer() }
        )
        self.input = input
        clipboard = ClipboardSync { [weak bridge] text, hash in bridge?.sendClipboard(text, hash: hash) }
        pointer = PointerShape { [weak bridge] kind in bridge?.sendCursor(kind) }
        assist = HelpAssist(bridge: bridge, screen: screen, input: input)

        relay.set { [weak self, weak input] event in
            switch event.type {
            case "mouse", "scroll", "key", "text_commit":
                input?.play(event)
            case "clipboard_sync":
                // Waits in the row of the keys: "paste" often follows at once.
                input?.after { [weak self] in
                    DispatchQueue.main.sync {
                        MainActor.assumeIsolated { self?.takeClipboard(event) }
                    }
                }
            default:
                DispatchQueue.main.async { [weak self] in self?.handle(event) }
            }
        }
        screenObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.screen.screenChanged()
                self?.assist.screensChanged()
            }
        }
    }

    /// Nine digits, or empty while there is none.
    var number: String { isStopped ? "" : bridge.number }

    var status: HelpStatus { isStopped ? .over : bridge.status }

    func answer(request: UInt32, allow: Bool, control: Bool) -> Bool {
        !isStopped && bridge.answer(request: request, allow: allow, control: control)
    }

    func setControl(_ isAllowed: Bool) {
        guard !isStopped else { return }
        bridge.setControl(isAllowed)
        followControl()
    }

    // MARK: - Chat and questions

    var onText: ((String) -> Void)? {
        get { assist.onText }
        set { assist.onText = newValue }
    }

    func write(_ text: String) -> Bool { !isStopped && assist.write(text) }

    /// Nothing may stay pressed while the person is asked: the "key up" of the other side does not arrive then.
    func questionOpens() {
        input.releaseAll()
        assist.questionOpens()
    }

    func answer(_ tool: HelpStatus.Tool, isAllowed: Bool) {
        guard !isStopped else { return }
        guard tool == .info else {
            // This program offers nothing else, so nobody is asked about it.
            _ = bridge.setTool(tool, false)
            return
        }
        assist.answerInfo(isAllowed: isAllowed)
    }

    /// Ends the session at once and makes the number worthless.
    func stop() {
        guard !isStopped else { return }
        isStopped = true
        if let screenObserver { NotificationCenter.default.removeObserver(screenObserver) }
        bridge.stopHost()
        stopStreams()
        // Calls that are already on their way get time to finish.
        let bridge = self.bridge
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.callbackGrace) { bridge?.close() }
    }

    private func stopStreams() {
        screen.stop()
        clipboard.stop()
        pointer.stop()
        awake.set(false)
        input.releaseAll()
        assist.disconnected()
    }

    private func followControl() {
        if status.allowsInput {
            clipboard.start()
            pointer.start()
        } else {
            clipboard.stop()
            pointer.stop()
            input.releaseAll()
        }
    }

    // MARK: - What the core reports

    private func handle(status message: String) {
        guard !isStopped else { return }
        let message = message.lowercased()
        if message.hasPrefix("client connected:") {
            awake.set(true)
            screen.resetConditions()
            followControl()
            sendApps()
            assist.connected()
        } else if message.contains("disconnected") {
            stopStreams()
        }
    }

    private func handle(_ event: ControlEvent) {
        guard !isStopped else { return }
        switch event.type {
        case "link_quality":
            let tier = LinkTier(mode: event.linkMode)
            if tier != knownWay {
                knownWay = tier
                LogRecorder.shared.note(.way(tier))
            }
            screen.setLink(tier, rttMs: event.rttMs ?? 0)
        case "relay_budget":
            screen.setBudget(RelayBudget(event: event))
        case "stream_quality":
            screen.setQuality(ClientQuality(event: event))
        case "congestion_hint":
            screen.noteCongestion()
        case "request_keyframe":
            screen.requestKey()
        case "start_session":
            // There is only the whole screen. Nothing is recorded before the person said yes.
            guard status.phase == .running, event.bundleId == Self.screenApp || event.windowId == Self.screenWindow else { return }
            screen.start()
        case "stop_session":
            if event.windowId == Self.screenWindow { screen.stop() }
        case "audio_control":
            // The sound of this computer always stays on for the person in front of it.
            screen.setSound(event.audioEnabled ?? true)
        case "list_apps_req":
            sendApps()
        case "assist":
            if let message = event.assist { assist.receive(message) }
        default:
            // Files, command line, single windows and voice do not exist here.
            break
        }
    }

    private func takeClipboard(_ event: ControlEvent) {
        let isText = (event.clipKind ?? 0) == 0
        guard isText, status.allowsInput, let text = event.text else { return }
        clipboard.take(text)
    }

    // MARK: - What the other side gets to know

    private func sendApps() {
        send([["bundle_id": Self.screenApp, "name": Texts.wholeScreen, "english_name": "Full Desktop", "pid": 0,
               "window_count": 1, "cannot_quit": true]]) { bridge.sendApps($0) }
    }

    private func describeScreen(_ size: CGSize) {
        guard !isStopped, size.width > 0 else { return }
        send([["window_id": Self.screenWindow, "parent_window_id": 0, "kind": 0, "rel_x": 0, "rel_y": 0,
               "width": Double(size.width), "height": Double(size.height), "title": Texts.wholeScreen]]) { bridge.sendWindows($0) }
        bridge.report(streams: 1, fps: Self.mostFps)
    }

    private func send(_ list: [[String: Any]], _ deliver: (String) -> Void) {
        guard let data = try? JSONSerialization.data(withJSONObject: list), let json = String(data: data, encoding: .utf8) else { return }
        deliver(json)
    }
}

/// Holds back early events until the session is complete.
private final class EventRelay: @unchecked Sendable {
    private let lock = NSLock()
    private var handler: ((ControlEvent) -> Void)?
    private var early: [ControlEvent] = []

    func set(_ handler: @escaping (ControlEvent) -> Void) {
        lock.lock()
        defer { lock.unlock() }
        early.forEach(handler)
        early.removeAll()
        self.handler = handler
    }

    func receive(_ event: ControlEvent) {
        lock.lock()
        defer { lock.unlock() }
        if let handler { handler(event) } else { early.append(event) }
    }
}
