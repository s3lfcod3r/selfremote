import AppKit
import HelpLogic
import SelfLook

/// Everything beside picture, sound and input: what this program offers, the choice of a screen, drawing, chat, facts.
/// Restart and administrator rights do not exist on the Mac.
@MainActor
final class HelpAssist {
    private let bridge: CoreBridge
    private let screen: ScreenStream
    private let input: InputInjector
    private let drawing = DrawingWindow()
    private var choice = ScreenChoice()
    private var isGathering = false
    /// Somebody has written something.
    var onText: ((String) -> Void)?

    init(bridge: CoreBridge, screen: ScreenStream, input: InputInjector) {
        self.bridge = bridge
        self.screen = screen
        self.input = input
        _ = choice.update(NSScreen.offered)
    }

    /// Also when the same person comes back after a gap.
    func connected() {
        _ = choice.update(NSScreen.offered)
        sendHost()
    }

    func disconnected() { drawing.clear() }

    /// A line must not cover the question.
    func questionOpens() { drawing.clear() }

    func receive(_ assist: Assist) {
        guard bridge.status.phase == .running else { return }
        switch assist {
        case .ask(.host): sendHost()
        // The core only lets it through once the person has said yes.
        case .ask(.info): if bridge.status.infoAllowed { sendFacts() }
        case .ask(let what): bridge.sendAssist(.answer(AssistAnswer(what: what, outcome: .unsupported)))
        case .text(let text): onText?(text)
        case .stroke(let stroke): drawing.receive(stroke, on: choice.shown)
        case .screen(let id): show(id)
        case .host, .answer: break
        }
    }

    func write(_ text: String) -> Bool {
        let status = bridge.status
        return status.phase == .running && !status.interrupted && bridge.sendAssist(.text(text))
    }

    func answerInfo(isAllowed: Bool) {
        // After a yes that came too late there is no question any more, and nothing is shown.
        guard bridge.setTool(.info, isAllowed) else { return }
        LogRecorder.shared.note(.tool(.info, isAllowed ? .on : .off))
        if isAllowed { sendFacts() } else { bridge.sendAssist(.answer(AssistAnswer(what: .info, outcome: .denied))) }
    }

    // MARK: - Screens

    /// The recording has begun: only now the mouse belongs to this screen.
    func recorded(_ display: CGDirectDisplayID) {
        input.use(display: display)
        guard choice.recorded != display else { return }
        let before = choice.shown
        choice.recorded = display
        if choice.shown != before { changed() }
    }

    func screensChanged() {
        drawing.clear()
        if choice.update(NSScreen.offered) { changed() }
    }

    private func show(_ id: UInt32) {
        // The other side gets to know either way what it sees.
        guard id != choice.shown, choice.want(id) else { return sendHost() }
        screen.show(display: id)
        changed()
    }

    private func changed() {
        drawing.clear()
        sendHost()
    }

    private func sendHost() {
        var host = AssistHost()
        (host.canChat, host.canDraw, host.canInfo) = (true, true, true)
        host.screens = choice.screens
        host.screen = choice.shown
        bridge.sendAssist(.host(host))
    }

    // MARK: - Facts

    private func sendFacts() {
        guard !isGathering else { return }
        isGathering = true
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let facts = ComputerFacts.gather()
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.isGathering = false
                // The person may have changed their mind meanwhile.
                guard self.bridge.status.infoAllowed else { return }
                self.bridge.sendAssist(.answer(AssistAnswer(what: .info, outcome: .done, facts: facts)))
            }
        }
    }
}
