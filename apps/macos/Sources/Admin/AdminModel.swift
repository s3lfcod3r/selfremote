import AdminLogic
import AppKit
import HelpLogic
import SelfLook

/// Everything the first window shows. `AdminController` fills it.
@MainActor
final class AdminModel: ObservableObject {
    enum Page: Equatable { case noServer, storage, locked, home, calling, returning, result(title: String, text: String, canRepeat: Bool) }
    enum LogState { case none, saved, failed }

    @Published var page = Page.home { didSet { if page != oldValue { logState = .none } } }
    @Published var logState = LogState.none
    @Published var server = ""
    @Published var deviceKey = ""
    @Published var hasCopied = false
    @Published var keyNote = ""
    @Published var number = "" {
        didSet {
            // A field that is typed in ignores a change made while it reports its own.
            guard DeviceNumber.shown(number) != number else { return }
            DispatchQueue.main.async { self.number = DeviceNumber.shown(self.number) }
        }
    }
    @Published var devices: [SavedDevice] = []
    @Published var online: Set<String>?
    @Published var bookNote = ""
    @Published var wakeNote = ""
    @Published var isAdding = false
    @Published var newName = ""
    @Published var newNumber = "" {
        didSet {
            // A field that is typed in ignores a change made while it reports its own.
            guard DeviceNumber.shown(newNumber) != newNumber else { return }
            DispatchQueue.main.async { self.newNumber = DeviceNumber.shown(self.newNumber) }
        }
    }
    @Published var callName = ""
    @Published var isWaiting = false

    var onSaveLog: (() -> Void)?
    var onCopyKey: (() -> Void)?
    var onChooseFile: (() -> Void)?
    var onConnect: ((_ number: String, _ name: String) -> Void)?
    var onRepeat: (() -> Void)?
    var onCancel: (() -> Void)?
    var onHome: (() -> Void)?
    var onSaveDevice: (() -> Void)?
    var onRemoveDevice: ((_ id: String) -> Void)?
    var onWake: ((SavedDevice) -> Void)?
}
