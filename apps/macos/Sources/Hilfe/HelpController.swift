import AppKit
import HelpLogic

/// Connects the window with the session: asks the core a few times a second and shows what it says.
@MainActor
final class HelpController {
    private static let pollInterval = 0.25
    private static let connectPatience = 12.0

    private let model: HelpModel
    private var session: HelpSession?
    private var timer: Timer?
    private var connectingSince = 0.0
    private var runningSince: Double?
    private var hasDeclined = false
    private let log = LogRecorder.shared
    private var seen: HelpStatus?
    private var wasInputBlocked = false

    init(model: HelpModel) {
        self.model = model
        model.onAnswer = { [weak self] in self?.answer(allow: $0, control: $1) }
        model.onControl = { [weak self] isAllowed in
            self?.session?.setControl(isAllowed)
            self?.update()
        }
        model.onEnd = { [weak self] in self?.finish(.person) }
        model.onToolAnswer = { [weak self] tool, isAllowed in
            self?.session?.answer(tool, isAllowed: isAllowed)
            self?.update()
        }
        model.chat.onSend = { [weak self] text in self?.session?.write(text) ?? false }
        model.onRestart = { [weak self] in
            self?.log.note(.newNumber)
            self?.start()
        }
    }

    func start() {
        close()
        hasDeclined = false
        runningSince = nil
        seen = nil
        wasInputBlocked = false
        // First the screen: macOS only gives the permission to a fresh start, and that brings a new number.
        guard Permissions.canSeeScreen else {
            log.note(.problem(.screenPermission, code: 0))
            model.show(HelpScreen(view: .permission))
            poll()
            return
        }
        connectingSince = Self.now()
        model.show(HelpScreen(view: .connecting))
        do {
            let session = try HelpSession()
            session.onStoppedByPerson = { [weak self] in self?.finish(.menu) }
            session.onText = { [weak self] text in self?.model.receive(text) }
            self.session = session
        } catch {
            log.note(.problem(.core, code: (error as? CoreBridge.StartError)?.step ?? 0))
            model.show(HelpScreen(view: .failed))
            return
        }
        poll()
    }

    func close() {
        timer?.invalidate()
        timer = nil
        session?.stop()
        session = nil
        model.chat.clear()
    }

    private static func now() -> Double { ProcessInfo.processInfo.systemUptime }

    private func poll() {
        let timer = Timer(timeInterval: Self.pollInterval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.update() }
        }
        // Also while a menu is open or the window is being moved.
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    private func update() {
        guard let session else {
            if model.screen.view == .permission, Permissions.canSeeScreen { start() }
            return
        }
        let status = session.status
        note(status)
        switch status.phase {
        case .asking:
            model.show(HelpScreen(view: .asking))
        case .running:
            let since = runningSince ?? Self.now()
            runningSince = since
            let question = followQuestion(session, status)
            model.show(HelpScreen(view: .running, control: status.control, isInputBlocked: status.control && !Permissions.canControl,
                                  seconds: Int(Self.now() - since), interrupted: status.interrupted, question: question))
        case .over:
            finish(hasDeclined ? .person : wasInterrupted ? .timeout : .helper)
        case .ready:
            model.show(waiting(session, status.network))
        }
    }

    private func followQuestion(_ session: HelpSession, _ status: HelpStatus) -> HelpStatus.Tool? {
        guard let question = status.question else { return nil }
        guard question == .info else {
            session.answer(question, isAllowed: false)
            return nil
        }
        if model.screen.question != question {
            log.note(.tool(.info, .asked))
            session.questionOpens()
        }
        return question
    }

    /// Writes down what is different from the last look.
    private func note(_ status: HelpStatus) {
        // The end is noted once, in `finish`. What was before it is still needed there.
        guard status.phase != .over else { return }
        let before = seen
        seen = status
        if before?.network != status.network { log.note(.server(status.network)) }
        if status.phase == .asking, before?.phase != .asking { log.note(.asked) }
        guard status.phase == .running else { return }
        if let before, before.phase == .running {
            if before.control != status.control { log.note(.control(status.control)) }
            if before.interrupted != status.interrupted { log.note(.interrupted(status.interrupted)) }
        }
        let isBlocked = status.control && !Permissions.canControl
        if isBlocked, !wasInputBlocked { log.note(.problem(.accessibility, code: 0)) }
        wasInputBlocked = isBlocked
    }

    private var wasInterrupted: Bool { seen?.interrupted ?? false }

    private func waiting(_ session: HelpSession, _ network: HelpStatus.Network) -> HelpScreen {
        if network == .reachable {
            connectingSince = Self.now()
            return HelpScreen(view: .ready, number: session.number)
        }
        // Short interruptions happen, for example when the computer wakes up.
        if Self.now() - connectingSince < Self.connectPatience { return HelpScreen(view: .connecting) }
        return HelpScreen(view: network == .refused ? .refused : .offline)
    }

    private func answer(allow: Bool, control: Bool) {
        guard let session else { return }
        let status = session.status
        guard status.phase == .asking else { return }
        if session.answer(request: status.requestId, allow: allow, control: control) {
            hasDeclined = !allow
            log.note(.answered(!allow ? .no : control ? .control : .view))
        }
        update()
    }

    private func finish(_ ending: LogEvent.Ending) {
        guard session != nil else { return }
        log.note(.ended(ending))
        close()
        model.show(HelpScreen(view: hasDeclined ? .declined : .ended))
    }
}
