import AdminLogic
import AppKit
import HelpLogic
import SelfLook
import UniformTypeIdentifiers

/// Leads from the first start over the certificate to the sessions. One session at a time.
@MainActor
final class AdminController {
    private static let lookPause: TimeInterval = 15
    private static let copiedTime: TimeInterval = 2
    private static let bookName = "computers.json"

    private let model: AdminModel
    private let core: AdminCore
    private let bookFile: URL
    private var book: DeviceBook?
    private var session: AdminSession?
    private var sessionWindow: SessionWindow?
    private var lastCall: (number: String, name: String)?
    private var filePanel: NSOpenPanel?
    private var lookTimer: Timer?
    private var comeBack: ComeBack?
    private var nextCall: DispatchWorkItem?
    private let logSaver: LogSaver
    var onHomeWanted: (() -> Void)?
    var onHomeUnwanted: (() -> Void)?

    init(model: AdminModel, core: AdminCore, folder: URL, logSaver: LogSaver) {
        self.model = model
        self.core = core
        self.logSaver = logSaver
        bookFile = folder.appendingPathComponent(Self.bookName)
        book = DeviceBook.read(bookFile)
        model.deviceKey = core.deviceKey
        model.onCopyKey = { [weak self] in self?.copyKey() }
        model.onChooseFile = { [weak self] in self?.chooseFile() }
        model.onConnect = { [weak self] number, name in self?.connect(number: number, name: name) }
        model.onRepeat = { [weak self] in
            guard let self, let last = self.lastCall else { return }
            self.connect(number: last.number, name: last.name)
        }
        model.onCancel = { [weak self] in self?.cancel() }
        model.onWake = { [weak self] device in self?.wake(device) }
        model.onHome = { [weak self] in self?.goHome() }
        model.onSaveDevice = { [weak self] in self?.saveDevice() }
        model.onRemoveDevice = { [weak self] id in
            guard let self, let book = self.book else { return }
            self.keep(book.removing(id: id))
        }
    }

    func start() {
        showBook()
        if book == nil { model.bookNote = Texts.bookBroken }
        goHome()
        lookTimer = Timer.scheduledTimer(withTimeInterval: Self.lookPause, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.look() }
        }
    }

    func close() {
        lookTimer?.invalidate()
        forgetRestart()
        session?.end()
    }

    private func goHome() {
        model.page = core.isUnlocked ? .home : .locked
        look()
    }

    // MARK: - Unlocking

    private func copyKey() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(model.deviceKey, forType: .string)
        model.hasCopied = true
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.copiedTime) { [weak model] in
            MainActor.assumeIsolated { model?.hasCopied = false }
        }
    }

    private func chooseFile() {
        if let filePanel { return filePanel.makeKeyAndOrderFront(nil) }
        let panel = NSOpenPanel()
        filePanel = panel
        panel.message = Texts.chooseFile
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.begin { [weak self] answer in
            LogSaver.forgetPlaces()
            guard let self else { return }
            self.filePanel = nil
            if answer == .OK, let file = panel.url { self.unlock(with: file) }
        }
    }

    private func unlock(with file: URL) {
        guard let handle = try? FileHandle(forReadingFrom: file), let bytes = try? handle.read(upToCount: KeyFile.mostBytes + 1) else {
            return refuse(Texts.keyNotAKey, code: 1)
        }
        try? handle.close()
        switch KeyFile.judge(bytes, device: model.deviceKey) {
        case .notAKey: return refuse(Texts.keyNotAKey, code: 1)
        case .expired: return refuse(Texts.keyExpired, code: 2)
        case .otherDevice: return refuse(Texts.keyOtherDevice, code: 3)
        case .plausible: break
        }
        // From here on the core decides: only it knows whether the signature is genuine.
        switch core.unlock(file: file) {
        case .done where core.isUnlocked:
            LogRecorder.shared.note(.keySaved)
            model.keyNote = ""
            goHome()
        case .notSaved: refuse(Texts.keyNotSaved, code: 5)
        case .done, .wrongFile, .broken: refuse(Texts.keyForeign, code: 4)
        }
    }

    private func refuse(_ text: String, code: Int) {
        LogRecorder.shared.note(.problem(.key, code: code))
        model.keyNote = text
    }

    // MARK: - My computers

    private func showBook() { model.devices = book?.devices ?? [] }

    private func saveDevice() {
        guard let next = book?.saving(name: model.newName, number: model.newNumber) else { return }
        guard keep(next) else { return }
        model.newName = ""
        model.newNumber = ""
        model.isAdding = false
        look()
    }

    @discardableResult
    private func keep(_ next: DeviceBook) -> Bool {
        do {
            try next.write(bookFile)
        } catch {
            LogRecorder.shared.note(.problem(.storage, code: (error as NSError).code))
            model.bookNote = Texts.bookNotSaved
            return false
        }
        book = next
        model.bookNote = ""
        showBook()
        return true
    }

    private func wake(_ device: SavedDevice) {
        let sent = device.wakeAddresses.map(AdminCore.wake)
        model.wakeNote = sent.contains(true) ? Texts.wakeSent : Texts.didNotWork
    }

    /// An own computer has said how it can be woken up. Only saved ones are remembered.
    private func remember(wakeMacs: [String], of number: String) {
        if let next = book?.remembering(wakeMacs: wakeMacs, of: number) { keep(next) }
    }

    private func look() {
        guard model.page == .home, let book, !book.devices.isEmpty, NSApp.isActive || model.online == nil else { return }
        core.probe(book.query) { [weak self] answer in
            DispatchQueue.main.async { [weak self] in
                if let online = DeviceBook.online(answer) { self?.model.online = online }
            }
        }
    }

    // MARK: - Sessions

    private func connect(number: String, name: String) {
        guard session == nil, core.isUnlocked else { return goHome() }
        forgetRestart()
        let number = DeviceNumber.digits(number)
        guard DeviceNumber.isComplete(number) else { return }
        let name = name.isEmpty ? book?.name(of: number) ?? "" : name
        lastCall = (number, name)
        model.callName = name.isEmpty ? DeviceNumber.shown(number) : name
        model.isWaiting = false
        model.wakeNote = ""
        model.page = .calling
        begin(number: number, name: name)
    }

    private func begin(number: String, name: String) {
        let session = AdminSession(core: core, number: number, name: name)
        self.session = session
        session.onStage = { [weak self] before, now in self?.follow(from: before, to: now) }
        session.onOver = { [weak self] ending in self?.finish(ending) }
        session.assist.onWakeMacs = { [weak self] macs in self?.remember(wakeMacs: macs, of: number) }
        session.start()
    }

    private func follow(from before: AdminSession.Stage, to now: AdminSession.Stage) {
        model.isWaiting = now == .waiting
        // Back again: from here on it is a call like any other.
        if now == .waiting || now == .open { forgetRestart() }
        if now == .waiting { model.page = .calling }
        guard now == .open, sessionWindow == nil, let session else { return }
        let window = SessionWindow(session: session, logSaver: logSaver)
        sessionWindow = window
        window.open()
        onHomeUnwanted?()
    }

    private func finish(_ ending: AdminSession.Ending) {
        if comeBack != nil, case .refused(let refusal) = ending, callAgain(after: refusal) { return }
        forgetRestart()
        // First the other window: the program ends with its last one.
        switch ending {
        case .restarting(let number): waitForRestart(number)
        case .person: goHome()
        case .otherPerson: model.page = .result(title: Texts.endedTitle, text: Texts.otherEndedText, canRepeat: true)
        case .lost: model.page = .result(title: Texts.endedTitle, text: Texts.lostText, canRepeat: true)
        case .refused(let refusal):
            let (title, text) = Texts.refusal(refusal)
            model.page = .result(title: title, text: text, canRepeat: true)
        }
        onHomeWanted?()
        sessionWindow?.close()
        sessionWindow = nil
        session = nil
    }

    // MARK: - After a restart

    private func cancel() {
        guard let session else {
            forgetRestart()
            return goHome()
        }
        session.end()
    }

    private func forgetRestart() {
        nextCall?.cancel()
        nextCall = nil
        comeBack = nil
    }

    private func waitForRestart(_ number: String) {
        comeBack = ComeBack(number: number, at: ProcessInfo.processInfo.systemUptime)
        guard comeBack != nil else {
            model.page = .result(title: Texts.endedTitle, text: Texts.lostText, canRepeat: true)
            return
        }
        lastCall = (number, lastCall?.name ?? "")
        model.isWaiting = false
        model.page = .returning
        callLater(ComeBack.firstPause)
    }

    /// False when it makes no sense any more, then the reason is shown.
    private func callAgain(after refusal: Refusal) -> Bool {
        guard let pause = comeBack?.pause(after: refusal, at: ProcessInfo.processInfo.systemUptime) else { return false }
        session = nil
        callLater(pause)
        return true
    }

    private func callLater(_ pause: TimeInterval) {
        let next = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.session == nil, let plan = self.comeBack else { return }
                self.begin(number: plan.number, name: self.lastCall?.name ?? "")
            }
        }
        nextCall = next
        DispatchQueue.main.asyncAfter(deadline: .now() + pause, execute: next)
    }
}
