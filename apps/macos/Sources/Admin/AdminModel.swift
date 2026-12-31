import AdminLogic
import AppKit
import HelpLogic
import SelfLook

/// Everything the first window shows. `AdminController` fills it.
@MainActor
final class AdminModel: ObservableObject {
    enum Page: Equatable { case noServer, storage, locked, home, calling, result(title: String, text: String, canRepeat: Bool) }
    enum LogState { case none, saved, failed }

    @Published var page = Page.home { didSet { if page != oldValue { logState = .none } } }
    @Published var logState = LogState.none
    @Published var server = ""
    @Published var deviceKey = ""
    @Published var hasCopied = false
    @Published var keyNote = ""
    @Published var number = "" {
        didSet {
            let shown = DeviceNumber.shown(number)
            if shown != number { number = shown }
        }
    }
    @Published var devices: [SavedDevice] = []
    @Published var online: Set<String>?
    @Published var bookNote = ""
    @Published var isAdding = false
    @Published var newName = ""
    @Published var newNumber = "" {
        didSet {
            let shown = DeviceNumber.shown(newNumber)
            if shown != newNumber { newNumber = shown }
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
}
