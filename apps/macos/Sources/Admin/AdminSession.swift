import AdminLogic
import AdminMedia
import AppKit
import HelpLogic
import SelfLook

/// One connection to another computer, from the first call until it is over. A new connection needs a new object.
@MainActor
final class AdminSession: ObservableObject {
    enum Stage: Equatable { case dialing, waiting, open, resuming, over }
    enum Ending: Equatable { case person, otherPerson, lost, refused(Refusal), restarting(number: String) }

    struct Numbers: Equatable {
        var seconds = 0
        var fps = 0
        var kbps = 0
        var rtt = 0
    }

    private static let answerTime: TimeInterval = 25
    private static let hostStatePause = 2
    private static let quietAfter: TimeInterval = 3.5
    /// A computer that goes down for a restart does not always say goodbye.
    private static let goneAfter: TimeInterval = 10
    private static let pictureLogPause = 5

    let number: String
    @Published private(set) var name: String
    @Published private(set) var stage = Stage.dialing
    @Published private(set) var way: LinkTier?
    @Published private(set) var system = RemoteSystem.windows
    @Published private(set) var canControl = true
    @Published private(set) var isQuiet = false
    @Published private(set) var numbers = Numbers()
    @Published private(set) var pictureSize = CGSize.zero
    @Published private(set) var hasPicture = false
    @Published private(set) var cursor = "arrow"
    @Published private(set) var hasSound = true
    @Published private(set) var quality = PictureQuality.automatic

    let files: FilesModel
    let terminal: TerminalModel
    let assist: AssistModel
    private(set) var player: PicturePlayer!
    var onStage: ((_ before: Stage, _ now: Stage) -> Void)?
    var onOver: ((Ending) -> Void)?

    private let core: AdminCore
    private let sound = SoundPlayer()
    private let awake = KeepAwake(reason: Texts.awakeReason)
    private let feed = PictureFeed()
    private var clipboard: ClipboardSync!
    private var isHevc = PicturePlayer.canHevc
    private var line = 0
    private var patience: DispatchWorkItem?
    private var clock: Timer?
    private var openedAt = Date()
    private var lostAt = Date()
    private var attempt = 0
    private var lastEvent = ProcessInfo.processInfo.systemUptime
    private var tick = 0

    init(core: AdminCore, number: String, name: String) {
        self.core = core
        self.number = number
        self.name = name
        files = FilesModel(core: core)
        terminal = TerminalModel(core: core)
        assist = AssistModel(core: core)
        let feed = self.feed
        player = PicturePlayer(
            onSize: { [weak self] size in
                DispatchQueue.main.async { [weak self] in self?.pictureChanged(size) }
            },
            onKeyNeeded: { core.requestKey(window: feed.window) },
            onHevcTrouble: { [weak self] in
                DispatchQueue.main.async { [weak self] in self?.leaveHevc() }
            }
        )
        clipboard = ClipboardSync { text, hash in core.clipboard(text, hash: hash) }
    }

    // MARK: - The line

    func start() {
        LogRecorder.shared.note(.connecting)
        dial()
    }

    func end(_ ending: Ending = .person) {
        guard stage != .over else { return }
        let wasOpen = stage == .open || stage == .resuming
        patience?.cancel()
        clock?.invalidate()
        files.interrupt()
        terminal.close()
        clipboard.stop()
        sound.stop()
        awake.set(false)
        if stage == .open { core.stopScreen() }
        core.disconnect()
        line += 1
        go(to: .over)
        assist.interrupt()
        if wasOpen { LogRecorder.shared.note(.ended(ending == .person ? .person : .lost)) }
        onOver?(ending)
    }

    private func dial() {
        line += 1
        let (line, feed, player, sound) = (self.line, self.feed, self.player!, self.sound)
        let handlers = LineHandlers(
            onNews: { [weak self] news in
                DispatchQueue.main.async { [weak self] in self?.handle(news, line: line) }
            },
            onEvent: { [weak self] event in
                DispatchQueue.main.async { [weak self] in self?.handle(event, line: line) }
            },
            onPicture: { packet in
                feed.note(packet)
                player.play(packet.data, isHevc: packet.isHevc, isKey: packet.isKey)
            },
            onSound: { data, codec, flags, channels, rate in
                sound.play(data, codec: codec, flags: flags, channels: channels, rate: rate)
            }
        )
        waitForAnswer()
        if !core.connect(number: number, handlers) { failed(.unreachable) }
    }

    private func waitForAnswer() {
        patience?.cancel()
        let current = line
        let next = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.line == current else { return }
                self.core.disconnect()
                self.failed(.unreachable)
            }
        }
        patience = next
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.answerTime, execute: next)
    }

    private func handle(_ news: LineNews, line: Int) {
        guard line == self.line, stage != .over else { return }
        switch news {
        case .step: break
        case .waiting:
            // The other person takes as long as it takes, the help program there sets the limit.
            patience?.cancel()
            if stage == .dialing {
                LogRecorder.shared.note(.asked)
                go(to: .waiting)
            }
        case .connected(let name): connected(name)
        case .failed(let refusal): failed(refusal)
        case .lost: if stage == .open, !restarts() { interrupted() }
        case .ended: if stage == .open, !restarts() { end(.otherPerson) }
        }
    }

    /// The line is gone because the other computer restarts: nobody is called back under the old number.
    private func restarts() -> Bool {
        let number = assist.desk.comeBackNumber
        guard !number.isEmpty else { return false }
        end(.restarting(number: number))
        return true
    }

    private func connected(_ hostName: String) {
        patience?.cancel()
        attempt = 0
        if name.isEmpty { name = hostName }
        if stage == .resuming {
            LogRecorder.shared.note(.interrupted(false))
        } else {
            openedAt = Date()
            LogRecorder.shared.note(.connected)
        }
        lastEvent = ProcessInfo.processInfo.systemUptime
        hasPicture = false
        canControl = true
        player.startOver()
        awake.set(true)
        core.setSound(hasSound)
        core.setQuality(quality, isHevc: isHevc)
        core.requestApps()
        core.startScreen()
        core.askHostState()
        assist.connected()
        clipboard.start()
        startClock()
        go(to: .open)
    }

    private func failed(_ refusal: Refusal) {
        patience?.cancel()
        line += 1 // What the old attempt still reports does not count.
        guard stage == .resuming else {
            LogRecorder.shared.note(.problem(Self.problem(refusal), code: 0))
            return end(.refused(refusal))
        }
        guard Resume.goesOn(after: refusal, lostFor: Date().timeIntervalSince(lostAt)) else { return end(.lost) }
        tryAgain()
    }

    private static func problem(_ refusal: Refusal) -> LogEvent.Problem {
        switch refusal {
        case .declined, .noReply, .busy: return .noAnswer
        case .tooOften: return .rateLimit
        case .unknownNumber, .unreachable: return .connect
        }
    }

    private func interrupted() {
        LogRecorder.shared.note(.interrupted(true))
        lostAt = Date()
        attempt = 0
        line += 1
        way = nil
        files.interrupt()
        terminal.interrupt()
        assist.interrupt()
        clipboard.stop()
        go(to: .resuming)
        tryAgain()
    }

    private func tryAgain() {
        let current = line
        let pause = Resume.pause(before: attempt)
        attempt += 1
        DispatchQueue.main.asyncAfter(deadline: .now() + pause) { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.stage == .resuming, self.line == current else { return }
                self.dial()
            }
        }
    }

    private func go(to next: Stage) {
        guard stage != next else { return }
        let before = stage
        stage = next
        onStage?(before, next)
    }

    // MARK: - What the other side reports

    private func handle(_ event: AdminEvent, line: Int) {
        guard line == self.line, stage == .open else { return }
        lastEvent = ProcessInfo.processInfo.systemUptime
        if files.receive(event) || terminal.receive(event) { return }
        switch event.type {
        case "link_quality": showLink(event)
        case "host_state": setControl(event.canControl ?? true)
        case "assist":
            if let message = event.assist { assist.receive(message) }
        case "cursor": cursor = event.kind ?? "arrow"
        case "clipboard_sync":
            if (event.clipKind ?? 0) == 0, let text = event.text { clipboard.take(text) }
        default: break
        }
    }

    private func showLink(_ event: AdminEvent) {
        if let name = event.peerOs, !name.isEmpty { system = RemoteSystem(name: name) }
        if let rtt = event.rttMs { numbers.rtt = rtt }
        let next = LinkTier(mode: event.linkMode)
        guard next != way else { return }
        way = next
        player.setFar(next == .relay)
        LogRecorder.shared.note(.way(next))
    }

    private func setControl(_ isAllowed: Bool) {
        guard isAllowed != canControl else { return }
        canControl = isAllowed
        LogRecorder.shared.note(.control(isAllowed))
        if isAllowed { clipboard.start() } else { clipboard.stop() }
    }

    // MARK: - Picture and numbers

    private func pictureChanged(_ size: CGSize) { pictureSize = size }

    private func leaveHevc() {
        guard isHevc else { return }
        isHevc = false
        core.setQuality(quality, isHevc: false)
    }

    private func startClock() {
        clock?.invalidate()
        clock = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.count() }
        }
    }

    private func count() {
        guard stage == .open else { return }
        tick += 1
        if tick % Self.hostStatePause == 0 { core.askHostState() }
        let now = ProcessInfo.processInfo.systemUptime
        let (fps, kbps) = feed.numbers(at: now)
        numbers = Numbers(seconds: Int(Date().timeIntervalSince(openedAt)), fps: fps, kbps: kbps, rtt: numbers.rtt)
        let silence = now - max(lastEvent, feed.last ?? 0)
        isQuiet = silence > Self.quietAfter
        assist.tick()
        if silence > Self.goneAfter, restarts() { return }
        if !hasPicture, feed.last.map({ now - $0 < Self.quietAfter }) ?? false, pictureSize != .zero { hasPicture = true }
        if tick % Self.pictureLogPause == 0, fps > 0 {
            LogRecorder.shared.note(.picture(fps: fps, width: Int(pictureSize.width), height: Int(pictureSize.height), kbps: kbps, rtt: numbers.rtt))
        }
    }

    // MARK: - What the person here does

    func setSound(_ isOn: Bool) {
        hasSound = isOn
        sound.set(isOn)
        core.setSound(isOn)
    }

    func setQuality(_ next: PictureQuality) {
        quality = next
        core.setQuality(next, isHevc: isHevc)
    }

    func press(_ special: KeyPlan.Special) {
        let stroke = KeyPlan.special(special)
        key(stroke, isDown: true, isRepeat: false)
        key(stroke, isDown: false, isRepeat: false)
    }

    func place(in view: CGSize) -> PicturePlace { PicturePlace(view: view, picture: pictureSize, screen: feed.screen) }

    func mouse(_ kind: AdminCore.MouseKind, at point: CGPoint, button: UInt32, clicks: Int, held: KeyPlan.Modifiers) {
        guard stage == .open else { return }
        core.mouse(kind, at: point, window: feed.window, button: button, clicks: UInt32(max(1, min(3, clicks))), held: held)
    }

    func scroll(at point: CGPoint, dx: Double, dy: Double, isPrecise: Bool, held: KeyPlan.Modifiers) {
        guard stage == .open else { return }
        let move = ScrollPlan.move(dx: dx, dy: dy, isPrecise: isPrecise, system: system)
        core.scroll(at: point, window: feed.window, dx: move.dx, dy: move.dy, isPrecise: isPrecise, held: held)
    }

    func key(_ stroke: KeyPlan.Stroke, isDown: Bool, isRepeat: Bool) {
        guard stage == .open else { return }
        core.key(stroke, isDown: isDown, isRepeat: isRepeat, window: feed.window)
    }

    func write(_ text: String) {
        guard stage == .open, !text.isEmpty else { return }
        core.text(text, window: feed.window)
    }

    func offerClipboard() {
        if stage == .open { clipboard.offer() }
    }
}

/// What the packets say, for all threads.
private final class PictureFeed: @unchecked Sendable {
    private let lock = NSLock()
    private var counter = PictureCounter()
    private var lastWindow = AdminCore.wholeScreen
    private var lastScreen = CGSize.zero

    func note(_ packet: PicturePacket) {
        let now = ProcessInfo.processInfo.systemUptime
        lock.lock()
        defer { lock.unlock() }
        counter.add(bytes: packet.data.count, at: now)
        lastWindow = packet.window
        lastScreen = packet.screen
    }

    private func read<Value>(_ work: () -> Value) -> Value {
        lock.lock()
        defer { lock.unlock() }
        return work()
    }

    var window: UInt32 { read { lastWindow } }
    var screen: CGSize { read { lastScreen } }
    var last: TimeInterval? { read { counter.last } }
    func numbers(at now: TimeInterval) -> (fps: Int, kbps: Int) { read { counter.numbers(at: now) } }
}
