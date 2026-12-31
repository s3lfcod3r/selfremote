import SwiftUI

/// Name and version at the top of a window.
public struct ProgramHeader: View {
    private let version: String
    public init(version: String) { self.version = version }

    public var body: some View {
        HStack(spacing: 8) {
            Image(nsImage: Theme.logo).resizable().interpolation(.high).frame(width: 20, height: 20)
            (Text("Self").foregroundColor(Theme.wordmark) + Text("Remote").foregroundColor(Theme.accentText)).font(Theme.mark(14))
            Text(version).font(Theme.font(12)).foregroundStyle(Theme.quiet)
        }
        .frame(maxWidth: .infinity, minHeight: 40)
        .accessibilityElement(children: .combine)
    }
}

public struct PageTitle: View {
    private let text: String
    public init(text: String) { self.text = text }

    public var body: some View {
        Text(text).font(Theme.font(24, .semibold)).multilineTextAlignment(.center).accessibilityAddTraits(.isHeader)
    }
}

public struct PageText: View {
    private let text: String
    public init(text: String) { self.text = text }

    public var body: some View {
        Text(text).font(Theme.font(15)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center).lineSpacing(3)
            .fixedSize(horizontal: false, vertical: true).padding(.top, 8)
    }
}

/// What to do, one after the other.
public struct Steps: View {
    private let texts: [String]
    public init(texts: [String]) { self.texts = texts }

    public var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(texts.enumerated()), id: \.offset) { index, step in
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text("\(index + 1)").font(Theme.mono(14)).foregroundStyle(Theme.accentText)
                    Text(step).font(Theme.font(15)).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(16)
        .background(Theme.field, in: RoundedRectangle(cornerRadius: 8))
    }
}

/// "Save log" and what became of it.
public struct LogLink: View {
    private let title: String
    private let note: String
    private let action: () -> Void

    public init(title: String, note: String, action: @escaping () -> Void) {
        self.title = title
        self.note = note
        self.action = action
    }

    public var body: some View {
        VStack(spacing: 6) {
            Button(action: action) {
                Text(title).font(Theme.font(13)).underline().foregroundStyle(Theme.accentText).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if !note.isEmpty {
                Text(note).font(Theme.font(13)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity)
    }
}
