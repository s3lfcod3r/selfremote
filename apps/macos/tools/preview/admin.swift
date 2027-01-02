// Shows every page of the admin program with made-up values and takes a picture of each. scripts/build-macos.sh puts
// this file in the place of Sources/Admin/main.swift in a copy, so the program itself needs no switch for it.
//   SelfRemote-Admin <folder> [-AppleLanguages "(de)"]
import AdminLogic
import AppKit
import HelpLogic
import SelfLook

@MainActor
final class Gallery: NSObject, NSApplicationDelegate {
    static let shared = Gallery()

    private static let server = "help.example.net"
    private static let settle: UInt64 = 600_000_000
    private static let deviceKey = String(repeating: "0123456789abcdef", count: 4)
    private static let devices = [
        SavedDevice(id: "111222333", name: (Texts.language == "de") ? "Büro" : "Office", number: "111222333"),
        SavedDevice(id: "444555666", name: "Laptop", number: "444555666"),
    ]
    private static let places = [
        RemotePlace(label: "home", path: "/home/test", kind: "home"),
        RemotePlace(label: "Desktop", path: "/home/test/Desktop", kind: "desktop"),
        RemotePlace(label: "Documents", path: "/home/test/Documents", kind: "documents"),
    ]

    private typealias Home = (name: String, fill: @MainActor (AdminModel) -> Void)
    private typealias Session = (name: String, fill: @MainActor (AdminSession) -> Void)

    private static func result(_ refusal: Refusal) -> AdminModel.Page {
        let (title, text) = Texts.refusal(refusal)
        return .result(title: title, text: text, canRepeat: true)
    }

    private static let homes: [Home] = [
        ("01-no-server", { $0.page = .noServer }),
        ("02-no-place", { $0.page = .storage }),
        ("03-locked", { $0.page = .locked }),
        ("04-locked-copied", { $0.page = .locked; $0.hasCopied = true }),
        ("05-locked-wrong-file", { $0.page = .locked; $0.keyNote = Texts.keyOtherDevice }),
        ("06-home-empty", { _ in }),
        ("07-home-computers", { $0.devices = devices; $0.online = ["111222333"]; $0.number = "123 456 789" }),
        ("08-home-adding", { $0.devices = devices; $0.online = []; $0.isAdding = true; $0.newName = "Test" }),
        ("09-home-list-broken", { $0.bookNote = Texts.bookBroken }),
        ("10-calling", { $0.page = .calling; $0.callName = "123 456 789" }),
        ("11-waiting", { $0.page = .calling; $0.callName = "123 456 789"; $0.isWaiting = true }),
        ("12-declined", { $0.page = result(.declined) }),
        ("13-no-answer", { $0.page = result(.noReply) }),
        ("14-unknown-number", { $0.page = result(.unknownNumber) }),
        ("15-unreachable", { $0.page = result(.unreachable) }),
        ("16-ended", { $0.page = .result(title: Texts.endedTitle, text: Texts.lostText, canRepeat: true) }),
        ("17-log-saved", { $0.logState = .saved }),
        ("18-returning", { $0.page = .returning; $0.callName = devices[0].name }),
        ("19-wake", { model in
            var asleep = devices[0]
            asleep.wakeMacs = ["02:00:00:00:00:01"]
            model.devices = [asleep, devices[1]]
            model.online = ["444555666"]
            model.wakeNote = Texts.wakeSent
        }),
    ]

    private static let sessions: [Session] = [
        ("20-session-waiting", { $0.hasPicture = false }),
        ("21-session", { _ in }),
        ("22-session-view-only", { $0.canControl = false }),
        ("23-session-interrupted", { $0.stage = .resuming }),
        ("24-files-asking", { $0.files.isOpen = true; $0.files.note = .asking }),
        ("25-files-denied", { $0.files.isOpen = true; $0.files.note = .denied }),
        ("26-files-places", { $0.files.isOpen = true; $0.files.places = places }),
        ("27-files-folder", { session in
            session.files.isOpen = true
            session.files.places = places
            session.files.folder = listing
            session.files.chosen = ["/home/test/b.txt"]
            session.files.jobs = [FileJob(id: "1", name: "Bild.png", done: 40, total: 100)]
        }),
        ("28-terminal-asking", { $0.terminal.isOpen = true; $0.terminal.note = .asking }),
        ("29-terminal", { session in
            session.terminal.isOpen = true
            var screen = TerminalScreen(cols: 80, rows: 12)
            screen.feed(Data("test@example:~$ \u{1B}[32mls\u{1B}[0m\r\nBilder  Dokumente  notiz.txt\r\ntest@example:~$ ".utf8))
            session.terminal.screen = screen
        }),
        ("30-offers", { $0.assist.receive(.host(offer)) }),
        ("31-drawing", { $0.assist.receive(.host(offer)); $0.assist.setDrawing(true) }),
        ("32-chat", { session in
            session.assist.receive(.host(offer))
            session.assist.receive(.text((Texts.language == "de") ? "Ich sehe den Kreis." : "I can see the circle."))
            session.assist.show(.chat)
        }),
        ("33-chat-unread", { session in
            session.assist.receive(.host(offer))
            session.assist.receive(.text("Hallo"))
        }),
        ("34-question-waiting", { ask($0, .restart, .waiting) }),
        ("35-question-denied", { ask($0, .elevate, .denied) }),
        ("36-facts", { ask($0, .info, .done) }),
        ("37-restarting", { ask($0, .restart, .done) }),
    ]

    private static var offer: AssistHost {
        var host = AssistHost()
        (host.canChat, host.canDraw, host.canInfo, host.canRestart, host.canElevate) = (true, true, true, true, true)
        host.screens = [AssistScreen(id: 1, name: "DELL U2720Q", width: 2560, height: 1440, isMain: true),
                        AssistScreen(id: 2, name: "LG", width: 1920, height: 1080, isMain: false)]
        host.screen = 1
        return host
    }

    private static func ask(_ session: AdminSession, _ what: AssistWhat, _ outcome: AssistOutcome) {
        session.assist.receive(.host(offer))
        session.assist.ask(what)
        let facts = AssistFacts(system: "Windows 11 Pro 25H2", computer: "TESTPC", processor: "AMD Ryzen 7 7800X3D", memoryBytes: 34_359_738_368,
                                memoryFreeBytes: 12_884_901_888, disks: [AssistDisk(name: "C:", totalBytes: 999_000_000_000, freeBytes: 312_000_000_000)],
                                runningS: 183_600)
        session.assist.receive(.answer(AssistAnswer(what: what, outcome: outcome, number: what == .restart ? "123456789" : "",
                                                    facts: what == .info ? facts : nil)))
    }

    private static var listing: RemoteListing {
        var listing = RemoteListing()
        listing.path = "/home/test"
        listing.parentPath = "/home"
        listing.entries = [
            RemoteEntry(name: "Bilder", path: "/home/test/Bilder", isDir: true),
            RemoteEntry(name: "a.txt", path: "/home/test/a.txt", isDir: false, size: 1200),
            RemoteEntry(name: "b.txt", path: "/home/test/b.txt", isDir: false, size: 3_400_000),
        ]
        return listing
    }

    private var heights: Set<CGFloat> = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        Task {
            guard let core = makeCore() else {
                print("the core did not start")
                exit(1)
            }
            var missing = 0
            for (look, name) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
                NSApp.appearance = NSAppearance(named: name)
                for page in Self.homes { if await !show(page, look) { missing += 1 } }
                for page in Self.sessions { if await !show(page, look, core) { missing += 1 } }
            }
            let all = (Self.homes.count + Self.sessions.count) * 2
            if heights.count < 2 { print("the window does not follow its content: \(heights)"); exit(1) }
            print("pictures: \(all - missing) of \(all)")
            exit(missing == 0 ? 0 : 1)
        }
    }

    /// The core only takes a key that can exist, so this is a well-known one.
    /// A session needs one, but nothing here ever connects. The server does not exist.
    private func makeCore() -> AdminCore? {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("selfremote-gallery-\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let block = "SELFREMOTE-SERVER-1\nhttps://\(Self.server)\n58\(String(repeating: "66", count: 31))\n"
        guard let server = ServerBlock.parse(Data(block.padding(toLength: ServerBlock.length, withPad: " ", startingAt: 0).utf8)),
              AdminCore.use(server: server, folder: folder) else { return nil }
        return AdminCore(folder: folder)
    }

    private func show(_ page: Home, _ look: String) async -> Bool {
        let model = AdminModel()
        model.server = Self.server
        model.deviceKey = Self.deviceKey
        page.fill(model)
        let window = HomeWindow(model: model)
        window.open()
        return await withPicture(page.name, look, keep: window)
    }

    private func show(_ page: Session, _ look: String, _ core: AdminCore) async -> Bool {
        let session = AdminSession(core: core, number: "123456789", name: (Texts.language == "de") ? "Büro" : "Office")
        session.stage = .open
        session.way = .direct
        session.hasPicture = true
        session.pictureSize = CGSize(width: 1920, height: 1080)
        session.numbers = AdminSession.Numbers(seconds: 83, fps: 60, kbps: 9000, rtt: 12)
        page.fill(session)
        let saver = LogSaver(title: Texts.saveLog, program: "admin-mac", version: Texts.version, language: Texts.language)
        let window = SessionWindow(session: session, logSaver: saver)
        window.open()
        return await withPicture(page.name, look, keep: window)
    }

    private func withPicture(_ name: String, _ look: String, keep: AnyObject) async -> Bool {
        try? await Task.sleep(nanoseconds: Self.settle)
        guard let shown = NSApp.windows.last(where: { $0.isVisible && $0.styleMask.contains(.titled) }) else { return false }
        defer { shown.orderOut(nil) }
        if keep is HomeWindow { heights.insert(shown.frame.height) }
        let file = "\(CommandLine.arguments[1])/admin-\(Texts.language)-\(look)-\(name).png"
        return withExtendedLifetime(keep) { photograph(shown, file) || draw(shown, file) }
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
