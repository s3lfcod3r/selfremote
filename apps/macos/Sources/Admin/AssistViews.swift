import AdminLogic
import HelpLogic
import SelfLook
import SwiftUI

/// Which of several screens is shown.
struct ScreenMenu: View {
    @ObservedObject var assist: AssistModel

    var body: some View {
        Menu {
            Picker(Texts.screen, selection: Binding(get: { assist.host?.screen ?? 0 }, set: { assist.choose(screen: $0) })) {
                ForEach(Array(assist.desk.screens.enumerated()), id: \.element.id) { index, screen in
                    Text(verbatim: Texts.screen(index + 1, screen)).tag(screen.id)
                }
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: {
            BarLabel(icon: "display.2", name: Texts.screen)
        }
        .barMenu(Texts.screen)
    }
}

/// What is needed now and then.
struct MoreMenu: View {
    @ObservedObject var session: AdminSession
    @ObservedObject var assist: AssistModel
    let onRestart: () -> Void
    let onPicture: () -> Void
    let onSaveLog: () -> Void

    private func canAsk(_ what: AssistWhat) -> Bool {
        session.stage == .open && assist.desk.canAsk(what, hasControl: session.canControl)
    }

    var body: some View {
        Menu {
            Button(Texts.picture, action: onPicture).disabled(session.stage != .open || !session.hasPicture)
            if let host = assist.host {
                if host.canInfo { Button(Texts.facts) { assist.ask(.info) }.disabled(!canAsk(.info)) }
                if host.canElevate || host.isElevated {
                    Button(host.isElevated ? Texts.isElevated : Texts.elevate) { assist.ask(.elevate) }.disabled(!canAsk(.elevate))
                }
                if host.canRestart {
                    Divider()
                    Button(Texts.restart, action: onRestart).disabled(!canAsk(.restart))
                }
            }
            Divider()
            Button(Texts.saveLog, action: onSaveLog)
        } label: {
            BarLabel(icon: "ellipsis.circle", name: Texts.more)
        }
        .barMenu(Texts.more)
    }
}

/// What became of the last question.
struct AskNotice: View {
    let note: AskNote

    var body: some View {
        HStack(spacing: 10) {
            if note.isOpen {
                ProgressView().controlSize(.small)
            } else {
                Image(systemName: note.state == .done ? "checkmark.circle" : "info.circle")
                    .foregroundStyle(note.state == .done ? Theme.accentText : Theme.warn).accessibilityHidden(true)
            }
            Text(Texts.note(note)).font(Theme.font(14)).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(12)
        .background(Theme.field, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.border))
    }
}

/// Chat or facts, beside the picture.
struct AssistPane: View {
    @ObservedObject var assist: AssistModel
    let isOpen: Bool
    let system: RemoteSystem

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                Text(assist.side == .chat ? Texts.chat : Texts.facts).font(Theme.font(14, .semibold))
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.leading, 6)
                IconButton(icon: "xmark", name: Texts.close) { assist.show(.none) }
            }
            .padding(6)
            Rectangle().fill(Theme.divider).frame(height: 1)
            if assist.side == .chat {
                ChatView(chat: assist.chat, words: Texts.chatWords, canSend: isOpen && assist.canChat).padding(12)
            } else {
                ScrollView { FactsList(rows: assist.desk.facts.map { Texts.rows($0, system) } ?? []).padding(14) }
            }
        }
        .background(Theme.card)
    }
}

private struct FactsList: View {
    let rows: [(name: String, text: String)]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: row.name).font(Theme.font(13)).foregroundStyle(Theme.quiet)
                    Text(verbatim: row.text).font(Theme.font(14)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .combine)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The chat in the bar. Its own view, because only it follows what is written.
struct ChatButton: View {
    @ObservedObject var assist: AssistModel
    @ObservedObject var chat: ChatModel
    let action: () -> Void

    var body: some View {
        BarButton(icon: "bubble.left", name: Texts.chat, isOn: assist.side == .chat, action: action)
            .overlay(alignment: .topTrailing) {
                if chat.log.unread > 0 { UnreadDot().padding(5) }
            }
            .accessibilityValue(chat.log.unread > 0 ? Texts.unread : "")
    }
}
