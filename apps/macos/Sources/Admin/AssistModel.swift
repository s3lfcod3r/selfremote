import AdminLogic
import Foundation
import HelpLogic
import SelfLook

/// Chat, drawing, choice of a screen and the questions to the other person. What is shown depends on what the other
/// program offers; an older one offers nothing.
@MainActor
final class AssistModel: ObservableObject {
    enum Side { case none, chat, facts }

    @Published private(set) var desk = AssistDesk()
    @Published private(set) var isDrawing = false
    @Published private(set) var side = Side.none
    let chat = ChatModel()
    /// The addresses of the network cards, when this is an own computer.
    var onWakeMacs: (([String]) -> Void)?

    private let core: AdminCore

    init(core: AdminCore) {
        self.core = core
        chat.onSend = { [weak self] text in self?.write(text) ?? false }
    }

    private static func now() -> TimeInterval { ProcessInfo.processInfo.systemUptime }

    var host: AssistHost? { desk.host }
    var canChat: Bool { host?.canChat ?? false }
    var canDraw: Bool { host?.canDraw ?? false }

    // MARK: - The line

    /// Everybody starts from nothing, also after a gap.
    func connected() {
        desk = AssistDesk()
        core.sendAssist(.ask(.host))
    }

    func interrupt() {
        isDrawing = false
        desk = AssistDesk()
        if side == .facts { show(.none) }
    }

    func receive(_ assist: Assist) {
        let before = host?.screen
        switch desk.receive(assist, at: Self.now()) {
        case .host(let next)?:
            // What was drawn belongs to the screen before.
            if !next.canDraw || (before != nil && before != next.screen) { isDrawing = false }
            if !next.wakeMacs.isEmpty { onWakeMacs?(next.wakeMacs) }
        case .text(let text)?:
            if canChat { chat.receive(text) }
        case .answered(let note)?:
            follow(note)
        case nil:
            break
        }
    }

    /// Once a second.
    func tick() {
        var next = desk
        next.tick(at: Self.now())
        if next != desk { desk = next }
    }

    // MARK: - What the person here does

    func ask(_ what: AssistWhat) {
        desk.ask(what, at: Self.now())
        if let tool = Self.tool(what) { LogRecorder.shared.note(.tool(tool, .asked)) }
        core.sendAssist(.ask(what))
    }

    private func follow(_ note: AskNote) {
        if note.what == .info, note.state == .done { show(.facts) }
        if note.what == .restart, note.state == .done { isDrawing = false }
        guard let tool = Self.tool(note.what) else { return }
        switch note.state {
        case .done: LogRecorder.shared.note(.tool(tool, .on))
        case .denied, .failed: LogRecorder.shared.note(.tool(tool, .off))
        default: break
        }
    }

    private static func tool(_ what: AssistWhat) -> LogEvent.Tool? {
        switch what {
        case .host: return nil
        case .info: return .info
        case .restart: return .restart
        case .elevate: return .elevate
        }
    }

    func choose(screen id: UInt32) {
        guard id != host?.screen else { return }
        isDrawing = false
        core.sendAssist(.screen(id))
    }

    func setDrawing(_ isOn: Bool) { isDrawing = isOn && canDraw }

    func send(_ strokes: [AssistStroke]) { strokes.forEach { core.sendAssist(.stroke($0)) } }

    private func write(_ text: String) -> Bool { canChat && core.sendAssist(.text(text)) }

    func show(_ next: Side) {
        side = next
        chat.isOpen = next == .chat
    }
}
