import AdminLogic
import SelfLook
import SwiftUI

struct SessionContent: View {
    @ObservedObject var session: AdminSession
    @ObservedObject var files: FilesModel
    @ObservedObject var terminal: TerminalModel
    @ObservedObject var assist: AssistModel
    let onFullScreen: () -> Void
    let onSaveLog: (_ done: @escaping (Bool) -> Void) -> Void
    let onPicture: (_ done: @escaping (Bool) -> Void) -> Void
    @State private var lineNote = ""
    @State private var isRestartMeant = false

    var body: some View {
        VStack(spacing: 0) {
            bar
            line
            if session.stage == .open, !session.canControl { Warning(text: Texts.viewOnly(session.system)).padding(10) }
            if let note = assist.desk.note { AskNotice(note: note).padding(10) }
            HStack(spacing: 0) {
                VStack(spacing: 0) {
                    ZStack {
                        RemoteScreen(session: session, assist: assist)
                        cover
                    }
                    if terminal.isOpen {
                        line
                        TerminalArea(terminal: terminal).frame(height: 280)
                    }
                }
                if files.isOpen {
                    Rectangle().fill(Theme.divider).frame(width: 1)
                    FilesPane(files: files).frame(width: 340)
                } else if assist.side != .none {
                    Rectangle().fill(Theme.divider).frame(width: 1)
                    AssistPane(assist: assist, isOpen: session.stage == .open, system: session.system).frame(width: 300)
                }
            }
            line
            StatusLine(session: session, note: assist.isDrawing ? Texts.drawHint : lineNote)
        }
        .background(Theme.card)
        .foregroundStyle(Theme.text)
        .tint(Theme.accent)
        // There is room for one of them beside the picture.
        .onChange(of: assist.side) { _, side in if side != .none { files.close() } }
        .alert(Texts.restartTitle, isPresented: $isRestartMeant) {
            Button(Texts.restart, role: .destructive) { assist.ask(.restart) }
            Button(Texts.cancel, role: .cancel) {}
        } message: {
            Text(Texts.restartText)
        }
    }

    private var line: some View { Rectangle().fill(Theme.divider).frame(height: 1) }

    /// In a small window only the signs.
    private var bar: some View {
        ViewThatFits(in: .horizontal) {
            buttons
            buttons.environment(\.showsBarNames, false)
        }
        .frame(height: 54)
    }

    private func toggleFiles() {
        if files.isOpen { return files.close() }
        assist.show(.none)
        files.open()
    }

    private var buttons: some View {
        HStack(spacing: 4) {
            BarButton(icon: session.hasSound ? "speaker.wave.2" : "speaker.slash", name: Texts.sound, isOn: session.hasSound) {
                session.setSound(!session.hasSound)
            }
            BarButton(icon: "folder", name: Texts.files, isOn: files.isOpen, action: toggleFiles)
            if session.system.hasTerminal {
                BarButton(icon: "terminal", name: Texts.terminal, isOn: terminal.isOpen) { terminal.isOpen ? terminal.close() : terminal.open() }
            }
            KeysMenu(session: session)
            if assist.desk.hasChoice { ScreenMenu(assist: assist) }
            if assist.canDraw {
                BarButton(icon: "pencil.tip", name: Texts.draw, isOn: assist.isDrawing) { assist.setDrawing(!assist.isDrawing) }
            }
            if assist.canChat || assist.side == .chat {
                ChatButton(assist: assist, chat: assist.chat) { assist.show(assist.side == .chat ? .none : .chat) }
            }
            BarButton(icon: "arrow.up.left.and.arrow.down.right", name: Texts.fullScreen, isOn: false, action: onFullScreen)
            MoreMenu(session: session, assist: assist, onRestart: { isRestartMeant = true }, onPicture: {
                onPicture { isSaved in lineNote = isSaved ? Texts.pictureSaved : Texts.didNotWork }
            }, onSaveLog: {
                onSaveLog { isSaved in lineNote = isSaved ? Texts.logSavedShort : Texts.logFailed }
            })
            Spacer(minLength: 8)
            Button(Texts.disconnect) { session.end() }.buttonStyle(EndButton())
        }
        .padding(.horizontal, 10)
    }

    @ViewBuilder private var cover: some View {
        if session.stage == .resuming {
            Cover(text: Texts.resuming)
        } else if !session.hasPicture {
            Cover(text: Texts.waitingForPicture)
        }
    }
}

private struct Cover: View {
    let text: String
    var body: some View {
        HStack(spacing: 12) {
            ProgressView().controlSize(.small)
            Text(text).font(Theme.font(15, .semibold))
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 14)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.border))
    }
}

private struct BarNamesKey: EnvironmentKey { static let defaultValue = true }

extension EnvironmentValues {
    var showsBarNames: Bool {
        get { self[BarNamesKey.self] }
        set { self[BarNamesKey.self] = newValue }
    }
}

extension View {
    /// A menu that looks like the buttons beside it.
    func barMenu(_ name: String) -> some View {
        menuStyle(.borderlessButton).fixedSize().padding(.horizontal, 10).help(name).accessibilityLabel(name)
    }
}

struct BarLabel: View {
    let icon: String
    let name: String
    @Environment(\.showsBarNames) private var showsName
    var body: some View {
        HStack(spacing: 7) {
            Image(systemName: icon).font(.system(size: 14, weight: .medium))
            if showsName { Text(name).font(Theme.font(14)).lineLimit(1).fixedSize() }
        }
    }
}

struct BarButton: View {
    let icon: String
    let name: String
    let isOn: Bool
    let action: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: action) {
            BarLabel(icon: icon, name: name)
                .foregroundStyle(isOn ? Theme.accentText : Theme.text)
                .padding(.horizontal, 10)
                .frame(height: 36)
                .background(isOn ? Theme.accentSoft : isHovered ? Theme.fieldHover : .clear, in: RoundedRectangle(cornerRadius: 8))
                .contentShape(RoundedRectangle(cornerRadius: 8))
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .help(name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

private struct KeysMenu: View {
    @ObservedObject var session: AdminSession

    private var keys: [KeyPlan.Special] {
        switch session.system {
        case .windows: return KeyPlan.Special.allCases
        case .linux: return [.system, .closeTab, .switchWindow, .closeWindow]
        case .mac, .android: return []
        }
    }

    var body: some View {
        Menu {
            ForEach(keys, id: \.self) { key in Button(Texts.special(key)) { session.press(key) } }
            if !keys.isEmpty { Divider() }
            Picker(Texts.quality, selection: Binding(get: { session.quality }, set: { session.setQuality($0) })) {
                ForEach(PictureQuality.allCases, id: \.self) { Text(Texts.quality($0)).tag($0) }
            }
        } label: {
            BarLabel(icon: "keyboard", name: Texts.keys)
        }
        .barMenu(Texts.keys)
    }
}

private struct StatusLine: View {
    @ObservedObject var session: AdminSession
    let note: String

    private var numbers: [String] {
        guard session.stage == .open, session.hasPicture else { return [] }
        let size = session.pictureSize
        return [Texts.fps(session.numbers.fps), "\(Int(size.width)) × \(Int(size.height))", "\(session.numbers.rtt) ms"]
    }

    private var state: String {
        if session.stage == .resuming { return Texts.resuming }
        if session.isQuiet { return Texts.quiet }
        return session.way.map { $0 == .relay ? Texts.relay : Texts.direct } ?? Texts.dialing
    }

    var body: some View {
        HStack(spacing: 18) {
            HStack(spacing: 8) {
                Circle().fill(session.stage == .open && !session.isQuiet ? Theme.online : Theme.warn).frame(width: 8, height: 8)
                Text(state)
            }
            ForEach(numbers, id: \.self) { Text($0).font(Theme.mono(12)) }
            Spacer(minLength: 0)
            Text(note).lineLimit(1)
        }
        .font(Theme.font(13))
        .foregroundStyle(Theme.quiet)
        .padding(.horizontal, 16)
        .frame(height: 32)
        .accessibilityElement(children: .combine)
    }
}

/// A sentence and what can be done about it, for files and command line.
struct ToolNote: View {
    let text: String
    var isBusy = false
    var button: String?
    var action: () -> Void = {}

    var body: some View {
        VStack(spacing: 14) {
            if isBusy { ProgressView().controlSize(.small) }
            Text(text).font(Theme.font(14)).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            if let button { Button(button, action: action).buttonStyle(PlainButton()).frame(width: 200) }
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

private struct TerminalArea: View {
    @ObservedObject var terminal: TerminalModel

    var body: some View {
        ZStack {
            TerminalPane(model: terminal).opacity(terminal.note == .none ? 1 : 0.25)
            note
        }
        .background(Theme.card)
    }

    @ViewBuilder private var note: some View {
        switch terminal.note {
        case .none: EmptyView()
        case .loading: ToolNote(text: Texts.loading, isBusy: true)
        case .asking: ToolNote(text: Texts.terminalAsking, isBusy: true)
        case .denied: ToolNote(text: Texts.terminalDenied, button: Texts.askAgain) { terminal.start() }
        case .ended: ToolNote(text: Texts.terminalEnded, button: Texts.openAgain) { terminal.start() }
        case .lost: ToolNote(text: Texts.terminalLost, button: Texts.openAgain) { terminal.start() }
        }
    }
}
