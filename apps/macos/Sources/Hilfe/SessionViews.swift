import HelpLogic
import SelfLook
import SwiftUI

struct NumberPage: View {
    @ObservedObject var model: HelpModel
    private var isReady: Bool { model.screen.view == .ready && model.screen.number.count == 9 }

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: Texts.yourNumber)
            HStack(spacing: 6) {
                ForEach(Array(model.digits.enumerated()), id: \.offset) { index, group in
                    Text(group).font(Theme.mono(34)).frame(maxWidth: .infinity, minHeight: 88)
                        .background(index == 0 ? Theme.field : Theme.accentSoft, in: RoundedRectangle(cornerRadius: 8))
                }
            }
            .padding(.top, 20)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(isReady ? "\(Texts.yourNumber): \(model.screen.number.map(String.init).joined(separator: " "))" : Texts.fetchingNumber)

            Text(Texts.trust).font(Theme.font(15, .semibold)).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 18)
            Text(Texts.trustText).font(Theme.font(13)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 4)
            Button { model.copyNumber() } label: {
                Label(model.hasCopied ? Texts.copied : Texts.copyNumber, systemImage: model.hasCopied ? "checkmark" : "doc.on.doc")
            }
            .buttonStyle(PlainButton()).disabled(!isReady).padding(.top, 20)

            Rectangle().fill(Theme.divider).frame(height: 1).padding(.vertical, 18)
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Circle().fill(isReady ? Theme.online : Theme.neutral).frame(width: 9, height: 9)
                Text(isReady ? Texts.ready : Texts.fetchingNumber).font(Theme.font(14)).foregroundStyle(Theme.quiet)
                    .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

struct AskPage: View {
    @ObservedObject var model: HelpModel

    var body: some View {
        VStack(spacing: 0) {
            PageTitle(text: Texts.askTitle)
            PageText(text: Texts.askText)
            VStack(spacing: 8) {
                Choice(title: Texts.control, text: Texts.controlText, icon: "computermouse", isChosen: model.wantsControl) {
                    model.wantsControl = true
                }
                Choice(title: Texts.viewOnly, text: Texts.viewOnlyText, icon: "eye", isChosen: !model.wantsControl) {
                    model.wantsControl = false
                }
            }
            .padding(.vertical, 20)
            // Neither button reacts to Enter: someone who is typing must not allow access by accident.
            HStack(spacing: 10) {
                Button(Texts.decline) { model.onAnswer?(false, false) }.buttonStyle(PlainButton())
                Button(Texts.allow) { model.onAnswer?(true, model.wantsControl) }.buttonStyle(MainButton())
            }
        }
    }
}

private struct Choice: View {
    let title: String
    let text: String
    let icon: String
    let isChosen: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack(spacing: 12) {
                Image(systemName: icon).font(.system(size: 20)).frame(width: 24)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(Theme.font(15, .semibold))
                    Text(text).font(Theme.font(13)).foregroundStyle(Theme.quiet)
                }
                Spacer(minLength: 0)
                Image(systemName: isChosen ? "largecircle.fill.circle" : "circle")
                    .foregroundStyle(isChosen ? Theme.accentText : Theme.neutral)
            }
            .padding(14)
            .background(isChosen ? Theme.accentSoft : Theme.field, in: RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(isChosen ? Theme.accent : Theme.border))
            .contentShape(RoundedRectangle(cornerRadius: 8))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

private func clock(_ seconds: Int) -> String { String(format: "%02d:%02d", seconds / 60, seconds % 60) }

/// The bar during a session.
struct LiveBar: View {
    @ObservedObject var model: HelpModel
    private var screen: HelpScreen { model.screen }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 34, height: 34).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 0) {
                    Text(screen.interrupted ? Texts.interrupted : Texts.running).font(Theme.font(17, .semibold))
                    Text(clock(screen.seconds)).font(Theme.mono(14)).foregroundStyle(Theme.quiet).opacity(screen.interrupted ? 0.45 : 1)
                }
                Spacer(minLength: 0)
                Button(Texts.end) { model.onEnd?() }.buttonStyle(EndButton())
                FoldButton(icon: "chevron.down", name: Texts.fold) { model.isSmall = true }
            }
            .padding(EdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 10))
            Rectangle().fill(Theme.divider).frame(height: 1)
            if let question = screen.question { ToolQuestion(model: model, tool: question) } else { rows }
        }
        .overlay(Rectangle().fill(Theme.accent).frame(height: 2), alignment: .top)
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: 12) {
            if screen.interrupted { Text(Texts.interruptedText).fixedSize(horizontal: false, vertical: true) }
            Toggle(isOn: Binding(get: { screen.control }, set: { model.onControl?($0) })) {
                Text(Texts.shareInput).frame(maxWidth: .infinity, alignment: .leading)
            }
            .toggleStyle(.switch)
            if screen.isInputBlocked { InputHint() }
            ChatRow(chat: model.chat, canSend: !screen.interrupted)
            SaveLog(model: model)
            // Rows for open files and the command line belong here, once this program can open them.
        }
        .font(Theme.font(14))
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }
}

/// Takes the place of everything else in the bar, except the button that ends the session.
private struct ToolQuestion: View {
    @ObservedObject var model: HelpModel
    let tool: HelpStatus.Tool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(Texts.askInfo).font(Theme.font(16, .semibold)).fixedSize(horizontal: false, vertical: true)
            Text(Texts.askInfoText).font(Theme.font(14)).foregroundStyle(Theme.quiet).fixedSize(horizontal: false, vertical: true)
            // As with the first question: neither button reacts to Enter.
            HStack(spacing: 10) {
                Button(Texts.decline) { model.onToolAnswer?(tool, false) }.buttonStyle(PlainButton())
                Button(Texts.allow) { model.onToolAnswer?(tool, true) }.buttonStyle(MainButton())
            }
            .padding(.top, 10)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(16)
    }
}

private struct ChatRow: View {
    @ObservedObject var chat: ChatModel
    let canSend: Bool

    var body: some View {
        VStack(spacing: 8) {
            Button { chat.isOpen.toggle() } label: {
                HStack(spacing: 8) {
                    Image(systemName: "bubble.left").font(.system(size: 14, weight: .medium)).accessibilityHidden(true)
                    Text(Texts.chat)
                    if chat.log.unread > 0 { UnreadDot() }
                    Spacer(minLength: 0)
                    Image(systemName: chat.isOpen ? "chevron.up" : "chevron.down").font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(Theme.quiet).accessibilityHidden(true)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Texts.chat)
            .accessibilityValue(chat.log.unread > 0 ? Texts.unread : "")
            if chat.isOpen { ChatView(chat: chat, words: Texts.chatWords, canSend: canSend).frame(height: 200) }
        }
    }
}

/// Control is allowed here, macOS wants to be asked as well.
private struct InputHint: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(Texts.inputMissing).font(Theme.font(13)).fixedSize(horizontal: false, vertical: true)
            Button(Texts.openSettings) { Permissions.askForControl() }.buttonStyle(PlainButton())
        }
        .padding(12)
        .background(Theme.warnSoft, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.warn.opacity(0.5)))
    }
}

/// The bar made small. It never disappears: the person must see that someone is connected.
struct SmallBar: View {
    @ObservedObject var model: HelpModel

    var body: some View {
        HStack(spacing: 10) {
            Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 22, height: 22).accessibilityHidden(true)
            Text(clock(model.screen.seconds)).font(Theme.mono(14)).opacity(model.screen.interrupted ? 0.45 : 1)
            Spacer(minLength: 0)
            if model.screen.isInputBlocked { Image(systemName: "exclamationmark.triangle").foregroundStyle(Theme.warn) }
            FoldButton(icon: "chevron.up", name: Texts.unfold) { model.isSmall = false }
        }
        .padding(.horizontal, 12)
        .frame(height: 44)
        .help(model.screen.interrupted ? Texts.interrupted : Texts.running)
        .overlay(Rectangle().fill(Theme.accent).frame(height: 2), alignment: .top)
    }
}

private struct FoldButton: View {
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
