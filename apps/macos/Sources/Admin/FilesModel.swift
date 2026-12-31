import AdminLogic
import AppKit
import HelpLogic

struct FileJob: Identifiable, Equatable {
    let id: String
    let name: String
    var done: UInt64 = 0
    var total: UInt64 = 0
}

/// The files of the other computer. It shows them only after the person there has allowed it; this class asks and waits.
@MainActor
final class FilesModel: ObservableObject {
    enum Note: Equatable { case none, loading, asking, denied, notShared, lost }
    private struct Problem: Error { let reason: String }

    private static let replyTime: TimeInterval = 20
    private static let silence: TimeInterval = 40
    private static let askAgainAfter: UInt64 = 1_000_000_000
    private static let mostDepth = 32
    private static let lineIsGone = "line"

    @Published private(set) var places: [RemotePlace] = []
    @Published private(set) var folder: RemoteListing?
    @Published private(set) var note = Note.none
    @Published private(set) var jobs: [FileJob] = []
    @Published private(set) var result = ""
    @Published var chosen: Set<String> = []
    @Published private(set) var isOpen = false

    private let core: AdminCore
    private var separator = "/"
    private var lastRequest: UInt64 = 0
    private var replies: [UInt64: CheckedContinuation<AdminEvent, Error>] = [:]
    private var transfers: [String: (continuation: CheckedContinuation<Void, Error>, news: Date)] = [:]
    private var isAsking = false
    private var state: LogEvent.ToolState = .off
    private var watch: Timer?

    init(core: AdminCore) { self.core = core }

    var entries: [RemoteEntry] { folder?.entries ?? [] }
    var folderName: String { FileRules.shown(folder?.path ?? "") }

    func open() {
        isOpen = true
        if places.isEmpty { askForPlaces() }
    }

    func close() { isOpen = false }

    /// The line is gone. Whatever runs has failed.
    func interrupt() {
        if note != .denied, !places.isEmpty || isAsking { note = .lost }
        places = []
        folder = nil
        let (oldReplies, oldTransfers) = (replies, transfers)
        replies.removeAll()
        transfers.removeAll()
        oldReplies.values.forEach { $0.resume(throwing: Problem(reason: Self.lineIsGone)) }
        oldTransfers.values.forEach { $0.continuation.resume(throwing: Problem(reason: Self.lineIsGone)) }
        jobs.removeAll()
        followTransfers()
    }

    /// True when the event belonged to the files.
    func receive(_ event: AdminEvent) -> Bool {
        switch event.type {
        case "fs_response":
            if let id = event.reqId, let waiting = replies.removeValue(forKey: id) { waiting.resume(returning: event) }
            return true
        case "fs_transfer_progress":
            receiveProgress(event)
            return true
        default:
            return false
        }
    }

    // MARK: - Looking around

    func askForPlaces() {
        run {
            let answer = try await self.allowed { try await self.ask(["op": "get_roots"]) }
            self.separator = answer.pathSeparator.flatMap { $0.isEmpty ? nil : $0 } ?? "/"
            self.places = answer.roots ?? []
            self.folder = nil
        }
    }

    func show(path: String) {
        run {
            let answer = try await self.allowed { try await self.list(path) }
            self.folder = answer
        }
    }

    func goBack() {
        if let up = folder?.parentPath, !up.isEmpty, up != folder?.path { show(path: up) } else {
            folder = nil
            note = .none
            chosen.removeAll()
        }
    }

    private func run(_ work: @escaping @MainActor () async throws -> Void) {
        guard !isAsking else { return }
        isAsking = true
        note = .loading
        result = ""
        Task {
            defer { isAsking = false }
            do {
                try await work()
                chosen.removeAll()
                note = .none
                log(.on)
            } catch {
                fail((error as? Problem)?.reason ?? "")
            }
        }
    }

    private func fail(_ reason: String) {
        if reason == Self.lineIsGone { return note = .lost }
        // Without any place nothing was ever open there, whatever the words are.
        if places.isEmpty || FileRules.isRefused(reason) || FileRules.isAsking(reason) {
            places = []
            folder = nil
            note = .denied
            log(.off)
        } else {
            note = .notShared
        }
    }

    private func log(_ next: LogEvent.ToolState) {
        guard next != state else { return }
        state = next
        LogRecorder.shared.note(.tool(.files, next))
    }

    /// Repeats the question while the person there still thinks. Closing the panel ends the waiting.
    private func allowed<Answer>(_ work: () async throws -> Answer) async throws -> Answer {
        while true {
            do {
                return try await work()
            } catch let problem as Problem where FileRules.isAsking(problem.reason) && isOpen {
                note = .asking
                log(.asked)
                try await Task.sleep(nanoseconds: Self.askAgainAfter)
            }
        }
    }

    private func list(_ path: String) async throws -> RemoteListing {
        var answer = try await ask(["op": "list_dir", "path": path, "show_hidden": false])
        answer.entries = FileRules.sorted(answer.entries ?? [])
        return answer
    }

    @discardableResult
    private func ask(_ question: [String: Any]) async throws -> RemoteListing {
        lastRequest += 1
        let id = lastRequest
        let event: AdminEvent = try await withCheckedThrowingContinuation { waiting in
            replies[id] = waiting
            if !core.askFiles(question.merging(["req_id": id]) { _, new in new }) { giveUp(id) }
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.replyTime) { [weak self] in
                MainActor.assumeIsolated { self?.giveUp(id) }
            }
        }
        guard event.ok == true else { throw Problem(reason: event.error ?? "") }
        return event.resultJson ?? RemoteListing()
    }

    private func giveUp(_ id: UInt64) { replies.removeValue(forKey: id)?.resume(throwing: Problem(reason: "no-answer")) }

    // MARK: - Moving files

    /// From this Mac into the folder that is open.
    func send(_ files: [URL]) {
        guard let target = folder?.path, !files.isEmpty else {
            result = Texts.sendHint
            return
        }
        move(count: files.count) { index in
            let file = files[index]
            let name = FileRules.freeName(file.lastPathComponent, taken: self.entries.map(\.name) + files[..<index].map(\.lastPathComponent))
            try await self.upload(file, to: target, name: name, depth: 0)
        } finally: {
            if self.folder?.path == target { self.show(path: target) }
        }
    }

    func fetchChosen(to target: URL) {
        let wanted = entries.filter { chosen.contains($0.path) }
        move(count: wanted.count) { index in
            let taken = (try? FileManager.default.contentsOfDirectory(atPath: target.path)) ?? []
            let name = FileRules.freeName(FileRules.localName(wanted[index].name), taken: taken)
            try await self.download(wanted[index], to: target.appendingPathComponent(name), depth: 0)
        } finally: {}
    }

    func cancel(_ id: String) {
        core.cancelTransfer(id: id)
        finish(id, .failure(Problem(reason: "cancelled")))
    }

    /// One after the other, so that the picture keeps its share of the line.
    private func move(count: Int, _ work: @escaping @MainActor (Int) async throws -> Void, finally: @escaping @MainActor () -> Void) {
        guard count > 0 else { return }
        result = ""
        Task {
            var failed = 0
            for index in 0..<count {
                do { try await work(index) } catch { failed += 1 }
            }
            finally()
            result = failed > 0 ? Texts.failed(failed, of: count) : Texts.arrived(count)
        }
    }

    private func upload(_ file: URL, to folder: String, name: String, depth: Int) async throws {
        guard depth < Self.mostDepth else { throw Problem(reason: "depth") }
        let target = FileRules.join(folder, name, separator: separator)
        let kind = try file.resourceValues(forKeys: [.isDirectoryKey, .isRegularFileKey])
        if kind.isDirectory == true {
            try await ask(["op": "mkdir", "path": target])
            for inner in try FileManager.default.contentsOfDirectory(at: file, includingPropertiesForKeys: nil) {
                try await upload(inner, to: target, name: inner.lastPathComponent, depth: depth + 1)
            }
        } else if kind.isRegularFile == true {
            try await transfer(name: name) { core.upload(id: $0, from: file.path, to: target) }
        }
    }

    private func download(_ entry: RemoteEntry, to target: URL, depth: Int) async throws {
        guard depth < Self.mostDepth else { throw Problem(reason: "depth") }
        guard entry.isDir else {
            lastRequest += 1
            let request = lastRequest
            return try await transfer(name: entry.name) { id in
                watchDownload(request, id)
                return core.download(id: id, request: request, from: entry.path, to: target.path)
            }
        }
        let inside = try await list(entry.path)
        try FileManager.default.createDirectory(at: target, withIntermediateDirectories: false)
        var taken: [String] = []
        for inner in inside.entries ?? [] where !inner.isSymlink {
            let name = FileRules.freeName(FileRules.localName(inner.name), taken: taken)
            taken.append(name)
            try await download(inner, to: target.appendingPathComponent(name), depth: depth + 1)
        }
    }

    /// The other side answers a request for a file only when it refuses or begins.
    private func watchDownload(_ request: UInt64, _ id: String) {
        Task {
            let event = try? await withCheckedThrowingContinuation { replies[request] = $0 }
            if let event, event.ok != true { finish(id, .failure(Problem(reason: event.error ?? ""))) }
        }
    }

    private func transfer(name: String, _ start: (String) -> Bool) async throws {
        let id = UUID().uuidString.lowercased()
        jobs.append(FileJob(id: id, name: name))
        try await withCheckedThrowingContinuation { (waiting: CheckedContinuation<Void, Error>) in
            transfers[id] = (waiting, Date())
            followTransfers()
            if !start(id) { finish(id, .failure(Problem(reason: Self.lineIsGone))) }
        }
    }

    private func receiveProgress(_ event: AdminEvent) {
        guard let id = event.transferId, transfers[id] != nil else { return }
        transfers[id]?.news = Date()
        if let at = jobs.firstIndex(where: { $0.id == id }) {
            jobs[at].done = event.transferredBytes ?? 0
            jobs[at].total = event.totalBytes ?? 0
        }
        switch event.state {
        case 0: finish(id, .success(()))
        case 3, 4: finish(id, .failure(Problem(reason: event.error ?? "")))
        default: break
        }
    }

    private func finish(_ id: String, _ outcome: Result<Void, Error>) {
        jobs.removeAll { $0.id == id }
        transfers.removeValue(forKey: id)?.continuation.resume(with: outcome)
        followTransfers()
    }

    /// A running transfer reports several times a second. Long silence means it is dead.
    private func followTransfers() {
        if transfers.isEmpty {
            watch?.invalidate()
            watch = nil
        } else if watch == nil {
            watch = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    for (id, transfer) in self.transfers where Date().timeIntervalSince(transfer.news) > Self.silence { self.cancel(id) }
                }
            }
        }
    }
}
