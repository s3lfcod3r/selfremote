import SwiftUI

private struct SizeKey: PreferenceKey {
    static let defaultValue = CGSize.zero
    static func reduce(value: inout CGSize, nextValue: () -> CGSize) { value = nextValue() }
}

/// Chooses the page and tells the window how large it is.
struct HelpContent: View {
    @ObservedObject var model: HelpModel
    let onSize: (CGSize) -> Void

    private var isLive: Bool { model.screen.view == .running }
    private var width: CGFloat { isLive && model.isSmall ? HelpWindow.smallWidth : HelpWindow.fullWidth }

    var body: some View {
        page
            .frame(width: width)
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
        if isLive {
            if model.isSmall { SmallBar(model: model) } else { LiveBar(model: model) }
        } else {
            VStack(spacing: 0) {
                Header()
                VStack(spacing: 0) {
                    Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 74, height: 74)
                        .padding(.bottom, 16).accessibilityHidden(true)
                    if !model.server.isEmpty { ServerName(name: model.server) }
                    main
                    // A question gets an answer, nothing else.
                    if model.screen.view != .asking { SaveLog(model: model).padding(.top, 18) }
                }
                .padding(EdgeInsets(top: 14, leading: 30, bottom: 26, trailing: 30))
            }
        }
    }

    @ViewBuilder private var main: some View {
        switch model.screen.view {
        case .connecting, .ready: NumberPage(model: model)
        case .asking: AskPage(model: model)
        case .permission: PermissionPage()
        case .noServer: MessagePage(title: Texts.noServerTitle, text: Texts.noServer)
        case .failed: MessagePage(title: Texts.failedTitle, text: Texts.failed)
        case .offline: MessagePage(title: Texts.offline, text: Texts.offlineText, button: Texts.tryAgain, action: model.onRestart)
        case .refused: MessagePage(title: Texts.refused, text: Texts.refusedText, button: Texts.tryAgain, action: model.onRestart)
        case .declined: MessagePage(title: Texts.declined, text: Texts.endedText, button: Texts.newNumber, isMain: true, action: model.onRestart)
        case .ended, .running:
            MessagePage(title: Texts.ended, text: Texts.endedText, button: Texts.newNumber, isMain: true,
                        action: model.onRestart, coffee: { model.openCoffeePage() })
        }
    }
}

private struct Header: View {
    var body: some View {
        HStack(spacing: 8) {
            Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 20, height: 20)
            (Text("Self").foregroundColor(Theme.wordmark) + Text("Remote").foregroundColor(Theme.accentText)).font(Theme.mark(14))
            Text(Texts.version).font(Theme.font(12)).foregroundStyle(Theme.quiet)
        }
        .frame(maxWidth: .infinity, minHeight: 40)
        .accessibilityElement(children: .combine)
    }
}

/// For the person who wants to send the helper what went wrong.
struct SaveLog: View {
    @ObservedObject var model: HelpModel

    var body: some View {
        VStack(spacing: 6) {
            Button { model.onSaveLog?() } label: {
                Text(Texts.saveLog).font(Theme.font(13)).underline().foregroundStyle(Theme.accentText).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if model.logState != .none {
                Text(model.logState == .saved ? Texts.logSaved : Texts.logFailed)
                    .font(Theme.font(13)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// Whose program this is.
private struct ServerName: View {
    let name: String
    var body: some View {
        VStack(spacing: 0) {
            Text(Texts.helpFrom).font(Theme.font(14)).foregroundStyle(Theme.quiet)
            Text(name).font(Theme.font(18, .semibold)).foregroundStyle(Theme.accentText).multilineTextAlignment(.center)
        }
        .padding(.bottom, 18)
    }
}

struct PageTitle: View {
    let text: String
    var body: some View {
        Text(text).font(Theme.font(24, .semibold)).multilineTextAlignment(.center).accessibilityAddTraits(.isHeader)
    }
}

struct PageText: View {
    let text: String
    var body: some View {
        Text(text).font(Theme.font(15)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center).lineSpacing(3)
            .fixedSize(horizontal: false, vertical: true).padding(.top, 8)
    }
}

private struct MessagePage: View {
    let title: String
    let text: String
    var button: String?
    var isMain = false
    var action: (() -> Void)?
    var coffee: (() -> Void)?

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: title)
            PageText(text: text)
            if let button {
                Group {
                    if isMain {
                        Button(button) { action?() }.buttonStyle(MainButton())
                    } else {
                        Button(button) { action?() }.buttonStyle(PlainButton())
                    }
                }
                .padding(.top, 20)
            }
            // Only after a session, never during one.
            if let coffee {
                VStack(spacing: 2) {
                    Text(Texts.free).foregroundStyle(Theme.quiet)
                    Button(action: coffee) { Text(Texts.coffee).underline().foregroundStyle(Theme.accentText) }.buttonStyle(.plain)
                }
                .font(Theme.font(13))
                .padding(.top, 20)
            }
        }
    }
}

private struct PermissionPage: View {
    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: Texts.screenTitle)
            PageText(text: Texts.screenText)
            VStack(alignment: .leading, spacing: 12) {
                ForEach(Array(Texts.screenSteps.enumerated()), id: \.offset) { index, step in
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        Text("\(index + 1)").font(Theme.mono(14)).foregroundStyle(Theme.accentText)
                        Text(step).font(Theme.font(15)).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
            .background(Theme.field, in: RoundedRectangle(cornerRadius: 8))
            .padding(.top, 20)
            Button(Texts.openSettings) { Permissions.askForScreen() }.buttonStyle(MainButton()).padding(.top, 20)
            Button(Texts.openAgain) { AppDelegate.openAgain() }.buttonStyle(PlainButton()).padding(.top, 10)
            Text(Texts.screenStuck).font(Theme.font(13)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 16)
        }
    }
}
