import AdminLogic
import SelfLook
import SwiftUI

private struct SizeKey: PreferenceKey {
    static let defaultValue = CGSize.zero
    static func reduce(value: inout CGSize, nextValue: () -> CGSize) { value = nextValue() }
}

struct HomeContent: View {
    @ObservedObject var model: AdminModel
    let onSize: (CGSize) -> Void

    var body: some View {
        VStack(spacing: 0) {
            ProgramHeader(version: Texts.version)
            VStack(spacing: 0) {
                if model.page != .home {
                    Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 74, height: 74)
                        .padding(.bottom, 16).accessibilityHidden(true)
                }
                page
                LogLink(title: Texts.saveLog, note: model.logState == .none ? "" : model.logState == .saved ? Texts.logSaved : Texts.logFailed) {
                    model.onSaveLog?()
                }
                .padding(.top, 20)
            }
            .padding(EdgeInsets(top: 14, leading: 30, bottom: 26, trailing: 30))
        }
        .frame(width: HomeWindow.width)
        .fixedSize(horizontal: false, vertical: true)
        .background(GeometryReader { Color.clear.preference(key: SizeKey.self, value: $0.size) })
        .onPreferenceChange(SizeKey.self) { size in
            // Not in the middle of the layout.
            DispatchQueue.main.async { onSize(size) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Theme.card)
        .foregroundStyle(Theme.text)
        .tint(Theme.accent)
    }

    @ViewBuilder private var page: some View {
        switch model.page {
        case .noServer: Message(title: Texts.noServerTitle, text: Texts.noServer)
        case .storage: Message(title: Texts.storageTitle, text: Texts.storage)
        case .locked: LockedPage(model: model)
        case .home: HomePage(model: model)
        case .calling: CallingPage(model: model)
        case .returning: ReturningPage(model: model)
        case .result(let title, let text, let canRepeat):
            VStack(spacing: 0) {
                Message(title: title, text: text)
                HStack(spacing: 10) {
                    Button(Texts.back) { model.onHome?() }.buttonStyle(PlainButton())
                    if canRepeat { Button(Texts.tryAgain) { model.onRepeat?() }.buttonStyle(MainButton()) }
                }
                .padding(.top, 20)
            }
        }
    }
}

private struct Message: View {
    let title: String
    let text: String
    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: title)
            PageText(text: text)
        }
    }
}

/// Before the owner of the server has unlocked this program.
private struct LockedPage: View {
    @ObservedObject var model: AdminModel

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: Texts.lockedTitle)
            PageText(text: Texts.locked(model.server))
            Steps(texts: Texts.lockedSteps).padding(.top, 20)
            VStack(alignment: .leading, spacing: 4) {
                Text(Texts.deviceKey).font(Theme.font(13)).foregroundStyle(Theme.quiet)
                Text(model.deviceKey).font(Theme.mono(13)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                    .accessibilityLabel(Texts.deviceKey).accessibilityValue(model.deviceKey)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, 18)
            Button { model.onCopyKey?() } label: {
                Label(model.hasCopied ? Texts.copied : Texts.copyKey, systemImage: model.hasCopied ? "checkmark" : "doc.on.doc")
            }
            .buttonStyle(PlainButton()).padding(.top, 14)
            Button(Texts.chooseFile) { model.onChooseFile?() }.buttonStyle(MainButton()).padding(.top, 10)
            if !model.keyNote.isEmpty { Warning(text: model.keyNote).padding(.top, 14) }
        }
    }
}

struct Warning: View {
    let text: String
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: "exclamationmark.triangle").foregroundStyle(Theme.warn).accessibilityHidden(true)
            Text(text).font(Theme.font(14)).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(12)
        .background(Theme.warnSoft, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.warn.opacity(0.5)))
    }
}

private struct Entry: ViewModifier {
    @FocusState private var isFocused: Bool
    func body(content: Content) -> some View {
        content
            .textFieldStyle(.plain)
            .focused($isFocused)
            .padding(.horizontal, 12)
            .frame(minHeight: 46)
            .background(Theme.field, in: RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(isFocused ? Theme.accent : Theme.border, lineWidth: isFocused ? 2 : 1))
    }
}

private struct HomePage: View {
    @ObservedObject var model: AdminModel
    private var isComplete: Bool { DeviceNumber.isComplete(model.number) }
    private func connect() { if isComplete { model.onConnect?(model.number, "") } }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(Texts.connectTitle).font(Theme.font(24, .semibold)).accessibilityAddTraits(.isHeader)
            Text(Texts.connectText).font(Theme.font(15)).foregroundStyle(Theme.quiet).padding(.top, 4)
            HStack(spacing: 10) {
                TextField("123 456 789", text: $model.number).font(Theme.mono(22)).modifier(Entry())
                    .onSubmit(connect).accessibilityLabel(Texts.number)
                Button(Texts.connect, action: connect).buttonStyle(MainButton()).frame(width: 140).disabled(!isComplete)
            }
            .padding(.top, 16)
            Rectangle().fill(Theme.divider).frame(height: 1).padding(.vertical, 22)
            HStack {
                Text(Texts.myComputers).font(Theme.font(18, .semibold)).accessibilityAddTraits(.isHeader)
                Spacer()
                IconButton(icon: model.isAdding ? "xmark" : "plus", name: model.isAdding ? Texts.cancel : Texts.addComputer) {
                    model.isAdding.toggle()
                }
            }
            if model.isAdding { AddDevice(model: model).padding(.top, 8) }
            if !model.bookNote.isEmpty { Warning(text: model.bookNote).padding(.top, 8) }
            if !model.wakeNote.isEmpty {
                Text(model.wakeNote).font(Theme.font(14)).foregroundStyle(Theme.quiet).fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
            }
            if model.devices.isEmpty {
                Text(Texts.noComputers).font(Theme.font(14)).foregroundStyle(Theme.quiet).fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
            } else if model.devices.count > 5 {
                ScrollView { rows }.frame(height: 300).padding(.top, 8)
            } else {
                rows.padding(.top, 8)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var rows: some View {
        VStack(spacing: 6) {
            ForEach(model.devices) { device in
                DeviceRow(device: device, isOnline: model.online.map { $0.contains(device.id) }, onWake: { model.onWake?(device) },
                          onConnect: { model.onConnect?(device.number, device.name) }, onRemove: { model.onRemoveDevice?(device.id) })
            }
        }
    }
}

private struct AddDevice: View {
    @ObservedObject var model: AdminModel
    private var isReady: Bool {
        DeviceNumber.isComplete(model.newNumber) && !model.newName.trimmingCharacters(in: .whitespaces).isEmpty
    }

    var body: some View {
        VStack(spacing: 8) {
            TextField(Texts.name, text: $model.newName).font(Theme.font(15)).modifier(Entry())
            HStack(spacing: 8) {
                TextField(Texts.number, text: $model.newNumber).font(Theme.mono(15)).modifier(Entry())
                Button(Texts.save) { model.onSaveDevice?() }.buttonStyle(PlainButton()).frame(width: 130).disabled(!isReady)
            }
        }
    }
}

private struct DeviceRow: View {
    let device: SavedDevice
    let isOnline: Bool?
    let onWake: () -> Void
    let onConnect: () -> Void
    let onRemove: () -> Void
    @State private var isHovered = false

    var body: some View {
        HStack(spacing: 4) {
            Button(action: onConnect) {
                HStack(spacing: 12) {
                    Circle().fill(isOnline == true ? Theme.online : Theme.neutral).frame(width: 9, height: 9)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(device.name).font(Theme.font(15, .semibold)).lineLimit(1)
                        Text(DeviceNumber.shown(device.number)).font(Theme.mono(12)).foregroundStyle(Theme.quiet)
                    }
                    Spacer(minLength: 8)
                    if let isOnline {
                        Text(isOnline ? Texts.online : Texts.offline).font(Theme.font(13)).foregroundStyle(Theme.quiet)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint(Texts.connect)
            if isOnline == false, !device.wakeAddresses.isEmpty {
                IconButton(icon: "power", name: "\(Texts.wake): \(device.name)", action: onWake)
            }
            IconButton(icon: "trash", name: "\(Texts.remove): \(device.name)", action: onRemove)
        }
        .padding(EdgeInsets(top: 8, leading: 14, bottom: 8, trailing: 6))
        .background(isHovered ? Theme.fieldHover : Theme.field, in: RoundedRectangle(cornerRadius: 8))
        .onHover { isHovered = $0 }
    }
}

private struct CallingPage: View {
    @ObservedObject var model: AdminModel

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: model.isWaiting ? Texts.waiting : Texts.dialing)
            Text(model.callName).font(Theme.font(18, .semibold)).foregroundStyle(Theme.accentText).padding(.top, 6)
            if model.isWaiting { PageText(text: Texts.waitingText) }
            ProgressView().controlSize(.small).padding(.top, 20)
            Button(Texts.cancel) { model.onCancel?() }.buttonStyle(PlainButton()).padding(.top, 20)
        }
    }
}

/// The other computer restarts, and this program calls it until it is there again.
private struct ReturningPage: View {
    @ObservedObject var model: AdminModel

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: Texts.restarting)
            Text(model.callName).font(Theme.font(18, .semibold)).foregroundStyle(Theme.accentText).padding(.top, 6)
            PageText(text: Texts.restartingText)
            ProgressView().controlSize(.small).padding(.top, 20)
            Button(Texts.cancel) { model.onCancel?() }.buttonStyle(PlainButton()).padding(.top, 20)
        }
    }
}

struct IconButton: View {
    let icon: String
    let name: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: icon).font(.system(size: 14, weight: .semibold)).foregroundStyle(Theme.quiet)
                .frame(width: 34, height: 34).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
    }
}
