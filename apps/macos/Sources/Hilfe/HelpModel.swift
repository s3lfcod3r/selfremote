import AppKit
import Combine
import HelpLogic
import SelfLook

enum HelpView { case noServer, permission, connecting, ready, asking, running, ended, declined, offline, refused, failed }

enum LogState { case none, saved, failed }

/// Everything the window shows.
struct HelpScreen: Equatable {
    var view: HelpView
    var number = ""
    var control = false
    /// Control is allowed here, but macOS does not let it through yet.
    var isInputBlocked = false
    var seconds = 0
    var interrupted = false
    /// What the person is asked about right now.
    var question: HelpStatus.Tool?
}

@MainActor
final class HelpModel: ObservableObject {
    let server: String
    @Published private(set) var screen = HelpScreen(view: .connecting)
    @Published var wantsControl = true
    @Published var isSmall = false
    @Published var hasCopied = false
    @Published var logState = LogState.none
    let chat = ChatModel()

    var onViewChange: ((_ before: HelpView, _ now: HelpView) -> Void)?
    var onAnswer: ((_ allow: Bool, _ control: Bool) -> Void)?
    var onControl: ((Bool) -> Void)?
    var onEnd: (() -> Void)?
    var onQuestion: (() -> Void)?
    var onToolAnswer: ((_ tool: HelpStatus.Tool, _ isAllowed: Bool) -> Void)?
    var onRestart: (() -> Void)?
    var onSaveLog: (() -> Void)?

    init(server: String) { self.server = server }

    func show(_ next: HelpScreen) {
        guard next != screen else { return }
        let before = screen.view
        if before != next.view {
            isSmall = false
            hasCopied = false
            logState = .none
            if next.view == .asking { wantsControl = true }
        }
        let isAsked = next.question != nil && next.question != screen.question
        // A question is only understood when it can be read.
        if isAsked { isSmall = false }
        screen = next
        if before != next.view { onViewChange?(before, next.view) }
        if isAsked { onQuestion?() }
    }

    /// Shows a new message without taking the keyboard away from what the person is doing.
    func receive(_ text: String) {
        guard chat.receive(text) else { return }
        isSmall = false
        chat.isOpen = true
    }

    /// Three groups of three, or dashes while there is no number.
    var digits: [String] {
        let number = Array(screen.number)
        guard screen.view == .ready, number.count == 9 else { return ["–––", "–––", "–––"] }
        return stride(from: 0, to: 9, by: 3).map { String(number[$0..<($0 + 3)]) }
    }

    func copyNumber() {
        guard screen.view == .ready, screen.number.count == 9 else { return }
        let clipboard = NSPasteboard.general
        clipboard.clearContents()
        hasCopied = clipboard.setString(digits.joined(separator: " "), forType: .string)
    }

    func openCoffeePage() {
        if let page = URL(string: "https://ko-fi.com/s3lfcod3r") { NSWorkspace.shared.open(page) }
    }
}
