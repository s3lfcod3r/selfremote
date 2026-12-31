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

    init(model: HelpModel) {
        self.model = model
        model.onAnswer = { [weak self] in self?.answer(allow: $0, control: $1) }
        model.onControl = { [weak self] isAllowed in
            self?.session?.setControl(isAllowed)
            self?.update()
        }
        model.onEnd = { [weak self] in self?.finish() }
        model.onRestart = { [weak self] in self?.start() }
    }

    func start() {
        close()
        hasDeclined = false
        runningSince = nil
        // First the screen: macOS only gives the permission to a fresh start, and that brings a new number.
        guard Permissions.canSeeScreen else {
            model.show(HelpScreen(view: .permission))
            poll()
            return
        }
        connectingSince = Self.now()
        model.show(HelpScreen(view: .connecting))
        do {
            let session = try HelpSession()
            session.onStoppedByPerson = { [weak self] in self?.finish() }
            self.session = session
        } catch {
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
        switch status.phase {
        case .asking:
            model.show(HelpScreen(view: .asking))
        case .running:
            let since = runningSince ?? Self.now()
            runningSince = since
            model.show(HelpScreen(view: .running, control: status.control, isInputBlocked: status.control && !Permissions.canControl,
                                  seconds: Int(Self.now() - since), interrupted: status.interrupted))
        case .over:
            finish()
        case .ready:
            model.show(waiting(session, status.network))
        }
    }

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
        if session.answer(request: status.requestId, allow: allow, control: control) { hasDeclined = !allow }
        update()
    }

    private func finish() {
        guard session != nil else { return }
        close()
        model.show(HelpScreen(view: hasDeclined ? .declined : .ended))
    }
}
