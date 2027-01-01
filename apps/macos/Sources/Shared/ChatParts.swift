import HelpLogic
import SwiftUI

/// The chat of one session. Nothing of it is written down anywhere.
@MainActor
public final class ChatModel: ObservableObject {
    @Published public private(set) var log = ChatLog()
    @Published public var draft = ""
    /// Hands a text over to the other side. False when it cannot be sent now.
    public var onSend: ((String) -> Bool)?

    public init() {}

    public var isOpen: Bool {
        get { log.isOpen }
        set { if newValue != log.isOpen { log.isOpen = newValue } }
    }

    public func send() {
        guard let text = ChatLog.plain(draft), onSend?(text) == true else { return }
        log.write(text)
        draft = ""
    }

    /// True when there is something new to see.
    @discardableResult
    public func receive(_ text: String) -> Bool { log.receive(text) }

    public func clear() {
        log = ChatLog()
        draft = ""
    }
}

public struct ChatWords {
    let own: String
    let other: String
    let empty: String
    let placeholder: String
    let send: String

    public init(own: String, other: String, empty: String, placeholder: String, send: String) {
        self.own = own
        self.other = other
        self.empty = empty
        self.placeholder = placeholder
        self.send = send
    }
}

/// What was written, and a field to answer. It fills the place it gets.
public struct ChatView: View {
    @ObservedObject private var chat: ChatModel
    private let words: ChatWords
    private let canSend: Bool

    public init(chat: ChatModel, words: ChatWords, canSend: Bool) {
        self.chat = chat
        self.words = words
        self.canSend = canSend
    }

    public var body: some View {
        VStack(spacing: 8) {
            if chat.log.entries.isEmpty {
                Text(words.empty).font(Theme.font(13)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                entries
            }
            HStack(alignment: .bottom, spacing: 8) {
                // Return sends, a new line comes with Option.
                TextField(words.placeholder, text: $chat.draft, axis: .vertical)
                    .textFieldStyle(.plain).font(Theme.font(14)).lineLimit(1...4).onSubmit { chat.send() }
                    .padding(.horizontal, 10).padding(.vertical, 8)
                    .background(Theme.field, in: RoundedRectangle(cornerRadius: 8))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.border))
                Button { chat.send() } label: {
                    Image(systemName: "paperplane.fill").font(.system(size: 14, weight: .semibold)).foregroundStyle(Theme.accentText)
                        .frame(width: 34, height: 34).contentShape(Rectangle())
                }
                .buttonStyle(.plain).help(words.send).accessibilityLabel(words.send)
                .disabled(!canSend || ChatLog.plain(chat.draft) == nil)
            }
        }
    }

    private var entries: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(spacing: 6) {
                    ForEach(chat.log.entries) { entry in
                        Bubble(entry: entry, name: entry.isOwn ? words.own : words.other).id(entry.id)
                    }
                }
            }
            .onAppear { showLast(reader) }
            .onChange(of: chat.log.entries.last?.id) { _, _ in showLast(reader) }
        }
    }

    private func showLast(_ reader: ScrollViewProxy) {
        if let last = chat.log.entries.last?.id { reader.scrollTo(last, anchor: .bottom) }
    }
}

private struct Bubble: View {
    let entry: ChatLog.Entry
    let name: String

    var body: some View {
        // Exactly the letters that came: no links, no markup.
        Text(verbatim: entry.text).font(Theme.font(14)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 10).padding(.vertical, 7)
            .background(entry.isOwn ? Theme.accentSoft : Theme.field, in: RoundedRectangle(cornerRadius: 8))
            .frame(maxWidth: .infinity, alignment: entry.isOwn ? .trailing : .leading)
            .padding(entry.isOwn ? .leading : .trailing, 28)
            .accessibilityElement(children: .combine)
            .accessibilityLabel(Text(verbatim: "\(name): \(entry.text)"))
    }
}

/// There is something nobody has read yet.
public struct UnreadDot: View {
    public init() {}
    public var body: some View { Circle().fill(Theme.accent).frame(width: 8, height: 8).accessibilityHidden(true) }
}
