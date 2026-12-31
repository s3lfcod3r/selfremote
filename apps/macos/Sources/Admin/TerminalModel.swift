import AdminLogic
import Foundation
import HelpLogic

/// The command line of the other computer. It opens only after the person there has allowed it; this class asks and waits.
@MainActor
final class TerminalModel: ObservableObject {
    enum Note: Equatable { case none, loading, asking, denied, ended, lost }

    private static let askAgainAfter: TimeInterval = 1
    private static let mostUnseen = 64 * 1024

    @Published private(set) var note = Note.none
    @Published private(set) var isOpen = false
    /// Not published: the view draws it and is told by `onChange`.
    private(set) var screen = TerminalScreen(cols: 80, rows: 24)
    var onChange: ((_ newHistory: Int) -> Void)?

    private let core: AdminCore
    private var id: UInt32 = 0
    private var isRunning = false
    private var unseen = 0
    private var retry: DispatchWorkItem?
    private var state: LogEvent.ToolState = .off

    init(core: AdminCore) { self.core = core }

    func open() {
        isOpen = true
        if !isRunning, note != .asking, note != .loading { start() }
    }

    func close() {
        isOpen = false
        end(.none)
    }

    func start() {
        note = .loading
        screen = TerminalScreen(cols: screen.cols, rows: screen.rows)
        onChange?(0)
        ask()
    }

    func interrupt() {
        retry?.cancel()
        guard isRunning || note == .asking || note == .loading else { return }
        isRunning = false
        note = .lost
        log(.off)
    }

    /// True when the event belonged to the command line.
    func receive(_ event: AdminEvent) -> Bool {
        switch event.type {
        case "term_open_resp":
            if event.termId == id { opened(event) }
        case "term_data":
            guard event.termId == id, let data = event.dataB64.flatMap({ Data(base64Encoded: $0) }) else { return true }
            show(data)
        case "term_close":
            if event.termId == id, isRunning {
                isRunning = false
                note = .ended
                log(.off)
            }
        default:
            return false
        }
        return true
    }

    func type(_ text: String) {
        if isRunning { core.writeTerminal(id: id, text) } else if text == "\r", [.ended, .lost, .denied].contains(note) { start() }
    }

    func resize(cols: Int, rows: Int) {
        guard cols != screen.cols || rows != screen.rows else { return }
        screen.resize(cols: cols, rows: rows)
        if isRunning { core.resizeTerminal(id: id, cols: cols, rows: rows) }
        onChange?(0)
    }

    private func ask() {
        id += 1
        unseen = 0
        if !core.openTerminal(id: id, cols: screen.cols, rows: screen.rows) {
            note = .lost
            log(.off)
        }
    }

    private func opened(_ event: AdminEvent) {
        if event.ok == true {
            guard isOpen else { return core.closeTerminal(id: id) }
            isRunning = true
            note = .none
            log(.on)
        } else if FileRules.isAsking(event.error ?? ""), isOpen {
            note = .asking
            log(.asked)
            // The person there still thinks.
            let next = DispatchWorkItem { [weak self] in
                MainActor.assumeIsolated {
                    guard let self, self.isOpen, self.note == .asking else { return }
                    self.ask()
                }
            }
            retry = next
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.askAgainAfter, execute: next)
        } else {
            note = .denied
            log(.off)
        }
    }

    private func show(_ data: Data) {
        let before = screen.historyCount
        screen.feed(data)
        for reply in screen.takeReplies() { core.writeTerminal(id: id, reply) }
        unseen += data.count
        if unseen >= Self.mostUnseen {
            core.creditTerminal(id: id, bytes: unseen)
            unseen = 0
        }
        onChange?(max(0, screen.historyCount - before))
    }

    private func end(_ next: Note) {
        retry?.cancel()
        if isRunning { core.closeTerminal(id: id) }
        isRunning = false
        unseen = 0
        note = next
        log(.off)
    }

    private func log(_ next: LogEvent.ToolState) {
        guard next != state else { return }
        state = next
        LogRecorder.shared.note(.tool(.terminal, next))
    }
}
