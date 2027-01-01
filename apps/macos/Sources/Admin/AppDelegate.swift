import AdminLogic
import AppKit
import HelpLogic
import SelfLook

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    static let shared = AppDelegate()
    private static let goodbye = 0.3
    private static let folderName = "SelfRemote-Admin"

    private var window: HomeWindow?
    private var controller: AdminController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let other = otherInstance() {
            other.activate()
            NSApp.terminate(nil)
            return
        }
        NSApp.mainMenu = MainMenu.make()
        LogRecorder.shared.note(.start)

        let model = AdminModel()
        let logSaver = LogSaver(title: Texts.saveLog, program: "admin-mac", version: Texts.version, language: Texts.language)
        model.onSaveLog = { [weak model] in
            logSaver.save { isSaved in model?.logState = isSaved ? .saved : .failed }
        }
        let window = HomeWindow(model: model)
        self.window = window
        prepare(model, logSaver, window)
        window.open()
    }

    private func prepare(_ model: AdminModel, _ logSaver: LogSaver, _ window: HomeWindow) {
        guard let server = ServerBlock.read(bundle: Bundle.main.bundleURL) else {
            LogRecorder.shared.note(.problem(.noServer, code: 0))
            model.page = .noServer
            return
        }
        guard let folder = Self.folder(for: server) else {
            model.page = .storage
            return
        }
        guard AdminCore.use(server: server, folder: folder) else {
            LogRecorder.shared.note(.problem(.serverRefused, code: 0))
            model.page = .noServer
            return
        }
        guard let core = AdminCore(folder: folder), !core.deviceKey.isEmpty else {
            LogRecorder.shared.note(.problem(.core, code: 0))
            model.page = .storage
            return
        }
        model.server = server.host
        let controller = AdminController(model: model, core: core, folder: folder, logSaver: logSaver)
        controller.onHomeWanted = { [weak window] in window?.open() }
        controller.onHomeUnwanted = { [weak window] in window?.hide() }
        self.controller = controller
        controller.start()
    }

    /// The key of this device stays on this Mac, for this user only. Every server gets a folder of its own.
    private static func folder(for server: ServerBlock) -> URL? {
        let files = FileManager.default
        let own: [FileAttributeKey: Any] = [.posixPermissions: 0o700]
        do {
            let base = try files.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
            let top = base.appendingPathComponent(folderName, isDirectory: true)
            let name = String(server.host.map { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "." || $0 == "-") ? $0 : "_" })
            let folder = top.appendingPathComponent(name, isDirectory: true)
            try files.createDirectory(at: folder, withIntermediateDirectories: true, attributes: own)
            // Also when they were there before, with other rights.
            for place in [top, folder] { try files.setAttributes(own, ofItemAtPath: place.path) }
            return folder
        } catch {
            LogRecorder.shared.note(.problem(.storage, code: (error as NSError).code))
            return nil
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows { window?.open() }
        return false
    }

    func applicationWillTerminate(_ notification: Notification) {
        LogSaver.forgetPlaces()
        guard let controller else { return }
        controller.close()
        // The goodbye still has to get out, otherwise the other side waits.
        Thread.sleep(forTimeInterval: Self.goodbye)
    }

    private func otherInstance() -> NSRunningApplication? {
        guard let id = Bundle.main.bundleIdentifier else { return nil }
        let own = ProcessInfo.processInfo.processIdentifier
        return NSRunningApplication.runningApplications(withBundleIdentifier: id).first { $0.processIdentifier != own && !$0.isTerminated }
    }
}

@MainActor
enum MainMenu {
    static func make() -> NSMenu {
        let program = NSMenu()
        program.addItem(withTitle: Texts.about, action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        program.addItem(.separator())
        program.addItem(withTitle: Texts.hide, action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        program.addItem(withTitle: Texts.minimize, action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        let full = program.addItem(withTitle: Texts.fullScreen, action: #selector(NSWindow.toggleFullScreen(_:)), keyEquivalent: "f")
        full.keyEquivalentModifierMask = [.control, .command]
        program.addItem(withTitle: Texts.close, action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        program.addItem(.separator())
        program.addItem(withTitle: Texts.quit, action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")

        // Text fields only know these shortcuts when they stand in the menu.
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
