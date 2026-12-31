import AdminLogic
import AppKit
import SelfLook
import SwiftUI
import UniformTypeIdentifiers

/// The files of the other computer, beside its screen.
struct FilesPane: View {
    @ObservedObject var files: FilesModel

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                if files.folder != nil { IconButton(icon: "chevron.left", name: Texts.back) { files.goBack() } }
                Text(files.folder == nil ? Texts.files : files.folderName).font(Theme.font(14, .semibold))
                    .lineLimit(1).truncationMode(.head).frame(maxWidth: .infinity, alignment: .leading).padding(.leading, 6)
                IconButton(icon: "xmark", name: Texts.close) { files.close() }
            }
            .padding(6)
            Rectangle().fill(Theme.divider).frame(height: 1)
            content
            if !files.jobs.isEmpty || !files.result.isEmpty { progress }
            if files.folder != nil, files.note == .none { actions }
        }
        .background(Theme.card)
        .dropDestination(for: URL.self) { urls, _ in
            let local = urls.filter(\.isFileURL)
            files.send(local)
            return !local.isEmpty
        }
    }

    @ViewBuilder private var content: some View {
        switch files.note {
        case .loading: ToolNote(text: Texts.loading, isBusy: true)
        case .asking: ToolNote(text: Texts.filesAsking, isBusy: true)
        case .denied: ToolNote(text: Texts.filesDenied, button: Texts.askAgain) { files.askForPlaces() }
        case .lost: ToolNote(text: Texts.terminalLost, button: Texts.openAgain) { files.askForPlaces() }
        case .notShared: ToolNote(text: Texts.notShared, button: Texts.back) { files.goBack() }
        case .none:
            if files.folder == nil {
                list {
                    ForEach(files.places, id: \.path) { place in
                        FileRow(icon: "folder", name: Texts.place(place), size: nil, isChosen: false) { files.show(path: place.path) } open: {}
                    }
                }
            } else if files.entries.isEmpty {
                ToolNote(text: Texts.emptyFolder)
            } else {
                list {
                    ForEach(files.entries, id: \.path) { entry in
                        FileRow(icon: entry.isDir ? "folder" : "doc", name: entry.name, size: entry.isDir ? nil : entry.size,
                                isChosen: files.chosen.contains(entry.path)) {
                            if files.chosen.remove(entry.path) == nil { files.chosen.insert(entry.path) }
                        } open: {
                            if entry.isDir { files.show(path: entry.path) }
                        }
                    }
                }
            }
        }
    }

    private func list<Rows: View>(@ViewBuilder _ rows: () -> Rows) -> some View {
        ScrollView {
            LazyVStack(spacing: 2) { rows() }.padding(8)
        }
        .frame(maxHeight: .infinity)
    }

    private var progress: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(files.jobs) { job in
                HStack(spacing: 6) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(job.name).font(Theme.font(13)).lineLimit(1).truncationMode(.middle)
                        ProgressView(value: job.total > 0 ? min(1, Double(job.done) / Double(job.total)) : 0)
                    }
                    IconButton(icon: "xmark", name: Texts.cancel) { files.cancel(job.id) }
                }
            }
            if !files.result.isEmpty {
                Text(files.result).font(Theme.font(13)).foregroundStyle(Theme.quiet).fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .background(Theme.field)
    }

    private var actions: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Button(Texts.fetch, action: fetch).buttonStyle(MainButton()).disabled(files.chosen.isEmpty)
                Button(Texts.send, action: send).buttonStyle(PlainButton())
            }
            Text(Texts.dropHint).font(Theme.font(12)).foregroundStyle(Theme.quiet).multilineTextAlignment(.center)
        }
        .padding(12)
    }

    private func fetch() {
        choose(canFiles: false, prompt: Texts.fetchTo) { urls in
            if let folder = urls.first { files.fetchChosen(to: folder) }
        }
    }

    private func send() {
        choose(canFiles: true, prompt: Texts.send) { files.send($0) }
    }

    private func choose(canFiles: Bool, prompt: String, _ done: @escaping ([URL]) -> Void) {
        let panel = NSOpenPanel()
        panel.canChooseFiles = canFiles
        panel.canChooseDirectories = true
        panel.canCreateDirectories = !canFiles
        panel.allowsMultipleSelection = canFiles
        panel.prompt = prompt
        panel.begin { answer in
            LogSaver.forgetPlaces()
            if answer == .OK { done(panel.urls) }
        }
    }
}

private struct FileRow: View {
    let icon: String
    let name: String
    let size: UInt64?
    let isChosen: Bool
    let choose: () -> Void
    let open: () -> Void
    @State private var isHovered = false

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon).foregroundStyle(icon == "folder" ? Theme.accentText : Theme.quiet).frame(width: 18)
                .accessibilityHidden(true)
            Text(name).font(Theme.font(14)).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 6)
            if let size {
                Text(Int64(clamping: size), format: .byteCount(style: .file)).font(Theme.font(12)).foregroundStyle(Theme.quiet)
            }
        }
        .padding(.horizontal, 10)
        .frame(height: 34)
        .background(isChosen ? Theme.accentSoft : isHovered ? Theme.field : .clear, in: RoundedRectangle(cornerRadius: 6))
        .contentShape(Rectangle())
        .onHover { isHovered = $0 }
        .gesture(TapGesture(count: 2).onEnded(open))
        .simultaneousGesture(TapGesture().onEnded(choose))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isChosen ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction(.default, choose)
        .accessibilityAction(named: Text(Texts.openFolder), open)
    }
}
