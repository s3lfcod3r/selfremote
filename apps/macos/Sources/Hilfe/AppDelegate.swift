import AppKit
import HelpLogic
import SelfLook

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    static let shared = AppDelegate()

    /// Passed along when the program opens itself again: the number of the one that is about to close.
    private static let replaces = "--replaces"

    private static let goodbye = 0.3

    private var window: HelpWindow?
    private var controller: HelpController?
    private let logSaver = LogSaver(title: Texts.saveLog, program: "help-mac", version: Texts.version, isGerman: Texts.isGerman)

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let other = otherInstance() {
            other.activate()
            NSApp.terminate(nil)
            return
        }
        NSApp.mainMenu = Self.menu()

        LogRecorder.shared.note(.start)
        let block = ServerBlock.read(bundle: Bundle.main.bundleURL)
        let server = block.flatMap { CoreBridge.use(server: $0) ? $0 : nil }
        if server == nil { LogRecorder.shared.note(.problem(block == nil ? .noServer : .serverRefused, code: 0)) }
        let model = HelpModel(server: server?.host ?? "")
        model.onSaveLog = { [weak self, weak model] in
            self?.logSaver.save { isSaved in model?.logState = isSaved ? .saved : .failed }
        }
        let window = HelpWindow(model: model)
        self.window = window
        if server == nil {
            // Without a server nothing is contacted, the window only says why.
            model.show(HelpScreen(view: .noServer))
        } else {
            let controller = HelpController(model: model)
            self.controller = controller
            controller.start()
        }
        window.open()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        window?.open()
        return false
    }

    func applicationWillTerminate(_ notification: Notification) {
        LogSaver.forgetPlaces()
        guard let controller else { return }
        controller.close()
        // The goodbye still has to get out, otherwise the other side waits for an answer.
        Thread.sleep(forTimeInterval: Self.goodbye)
    }

    /// macOS only hands over the permission for the screen to a program that starts afresh.
    static func openAgain() {
        let how = NSWorkspace.OpenConfiguration()
        how.createsNewApplicationInstance = true
        how.arguments = [replaces, String(ProcessInfo.processInfo.processIdentifier)]
        NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: how) { app, _ in
            let isOpen = app != nil
            DispatchQueue.main.async {
                if isOpen { NSApp.terminate(nil) }
            }
        }
    }

    private func otherInstance() -> NSRunningApplication? {
        guard let id = Bundle.main.bundleIdentifier else { return nil }
        let arguments = CommandLine.arguments
        var leaving: pid_t?
        if let at = arguments.firstIndex(of: Self.replaces), at + 1 < arguments.count { leaving = pid_t(arguments[at + 1]) }
        let own = ProcessInfo.processInfo.processIdentifier
        return NSRunningApplication.runningApplications(withBundleIdentifier: id)
            .first { $0.processIdentifier != own && $0.processIdentifier != leaving && !$0.isTerminated }
    }

    private static func menu() -> NSMenu {
        let program = NSMenu()
        program.addItem(withTitle: Texts.about, action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        program.addItem(.separator())
        program.addItem(withTitle: Texts.minimize, action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        program.addItem(withTitle: Texts.quit, action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")

        // The field of the chat only knows these shortcuts when they stand in the menu.
        let edit = NSMenu(title: Texts.edit)
        edit.addItem(withTitle: Texts.cut, action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: Texts.copy, action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: Texts.paste, action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: Texts.selectAll, action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")

        let bar = NSMenu()
        for menu in [program, edit] {
            let place = NSMenuItem()
            place.submenu = menu
            bar.addItem(place)
        }
        return bar
    }
}
