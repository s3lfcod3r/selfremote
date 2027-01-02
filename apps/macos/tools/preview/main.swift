// Shows every page of the real window with made-up values and takes a picture of each. scripts/build-macos.sh puts this
// file in the place of Sources/Hilfe/main.swift in a copy, so the program itself needs no switch for it.
//   SelfRemote-Hilfe <folder> [-AppleLanguages "(de)"]
import AppKit

@MainActor
final class Gallery: NSObject, NSApplicationDelegate {
    static let shared = Gallery()

    private struct Page {
        let name: String
        let screen: HelpScreen
        var viewOnly = false
        var isSmall = false
        var hasCopied = false
        var logState = LogState.none
        var hasChat = false
    }

    private static let server = "help.example.net"
    private static let settle: UInt64 = 600_000_000
    private static let pages = [
        Page(name: "01-no-server", screen: HelpScreen(view: .noServer)),
        Page(name: "02-permission", screen: HelpScreen(view: .permission)),
        Page(name: "03-connecting", screen: HelpScreen(view: .connecting)),
        Page(name: "04-ready", screen: HelpScreen(view: .ready, number: "123456789")),
        Page(name: "05-copied", screen: HelpScreen(view: .ready, number: "123456789"), hasCopied: true),
        Page(name: "06-asking-control", screen: HelpScreen(view: .asking)),
        Page(name: "07-asking-view-only", screen: HelpScreen(view: .asking), viewOnly: true),
        Page(name: "08-running-control", screen: HelpScreen(view: .running, control: true, seconds: 83)),
        Page(name: "09-running-view-only", screen: HelpScreen(view: .running, seconds: 83)),
        Page(name: "10-running-input-missing", screen: HelpScreen(view: .running, control: true, isInputBlocked: true, seconds: 83)),
        Page(name: "11-running-interrupted", screen: HelpScreen(view: .running, control: true, seconds: 83, interrupted: true)),
        Page(name: "12-running-small", screen: HelpScreen(view: .running, control: true, seconds: 83), isSmall: true),
        Page(name: "13-ended", screen: HelpScreen(view: .ended)),
        Page(name: "14-declined", screen: HelpScreen(view: .declined)),
        Page(name: "15-offline", screen: HelpScreen(view: .offline)),
        Page(name: "16-refused", screen: HelpScreen(view: .refused)),
        Page(name: "17-failed", screen: HelpScreen(view: .failed)),
        Page(name: "18-ended-log-saved", screen: HelpScreen(view: .ended), logState: .saved),
        Page(name: "19-running-log-saved", screen: HelpScreen(view: .running, control: true, seconds: 83), logState: .saved),
        Page(name: "20-failed-log-not-saved", screen: HelpScreen(view: .failed), logState: .failed),
        Page(name: "21-question-facts", screen: HelpScreen(view: .running, control: true, seconds: 83, question: .info)),
        Page(name: "22-chat", screen: HelpScreen(view: .running, control: true, seconds: 83), hasChat: true),
        Page(name: "23-chat-view-only", screen: HelpScreen(view: .running, seconds: 83), hasChat: true),
    ]

    private var heights: Set<CGFloat> = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        Task {
            var missing = 0
            for (look, name) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
                NSApp.appearance = NSAppearance(named: name)
                for page in Self.pages {
                    let isDone = await show(page, look: look)
                    if !isDone { missing += 1 }
                }
            }
            if heights.count < 2 { print("the window does not follow its content: \(heights)"); exit(1) }
            print("pictures: \(Self.pages.count * 2 - missing) of \(Self.pages.count * 2)")
            exit(missing == 0 ? 0 : 1)
        }
    }

    private func show(_ page: Page, look: String) async -> Bool {
        let model = HelpModel(server: page.screen.view == .noServer ? "" : Self.server)
        let window = HelpWindow(model: model)
        window.open()
        model.show(page.screen)
        model.wantsControl = !page.viewOnly
        model.isSmall = page.isSmall
        model.hasCopied = page.hasCopied
        model.logState = page.logState
        if page.hasChat { chat(model) }
        try? await Task.sleep(nanoseconds: Self.settle)
        guard let shown = NSApp.windows.last(where: { $0.isVisible && $0.styleMask.contains(.titled) }) else { return false }
        defer { shown.orderOut(nil) }
        heights.insert(shown.frame.height)
        let language = Texts.language
        let file = "\(CommandLine.arguments[1])/\(language)-\(look)-\(page.name).png"
        return withExtendedLifetime(window) { photograph(shown, file) || draw(shown, file) }
    }

    private func chat(_ model: HelpModel) {
        let isGerman = Texts.allow == "Erlauben"
        model.receive(isGerman ? "Hallo, siehst du den roten Kreis?" : "Hello, do you see the red circle?")
        model.chat.onSend = { _ in true }
        model.chat.draft = isGerman ? "Ja, was soll ich dort machen?" : "Yes, what should I do there?"
        model.chat.send()
    }

    private func photograph(_ window: NSWindow, _ file: String) -> Bool {
        let camera = Process()
        camera.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
        camera.arguments = ["-x", "-o", "-l\(window.windowNumber)", file]
        guard (try? camera.run()) != nil else { return false }
        camera.waitUntilExit()
        return camera.terminationStatus == 0 && FileManager.default.fileExists(atPath: file)
    }

    /// Without the permission for the screen the window can still draw itself.
    private func draw(_ window: NSWindow, _ file: String) -> Bool {
        guard let view = window.contentView, let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return false }
        view.cacheDisplay(in: view.bounds, to: picture)
        guard let data = picture.representation(using: .png, properties: [:]) else { return false }
        return (try? data.write(to: URL(fileURLWithPath: file))) != nil
    }
}

MainActor.assumeIsolated {
    let app = NSApplication.shared
    app.delegate = Gallery.shared
    app.setActivationPolicy(.regular)
    app.run()
}
