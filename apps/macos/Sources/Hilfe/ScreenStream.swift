import AppKit
import CoreMedia
import HelpLogic
import HelpMedia
@preconcurrency import ScreenCaptureKit

/// Carries sample buffers to another queue; nobody changes them on the way.
private struct Carried<Value>: @unchecked Sendable { let value: Value }

/// Records one screen and hands out packed pictures and sound. Everything runs on one queue.
final class ScreenStream: NSObject, @unchecked Sendable {
    struct PackedPicture: Sendable {
        let data: Data
        let isKey: Bool
        let isHevc: Bool
        let timeUs: UInt64
        let width: UInt16
        let height: UInt16
    }

    private enum Limit {
        static let mergeDelay = 0.2
        static let tick = 0.1
        static let picturesUnderway = 2
        static let refinePasses = 6
        static let refineAfter = 0.18
        static let refineDone = 512
        static let pointerRest = 4.0
        static let congestionStep = 1.0
        static let congestionRest = 8.0
        static let retry = 1.0
        static let reportEvery = 5.0
        static let userStopped = -3817 // SCStreamError.Code.userStopped
    }

    private let onPicture: @Sendable (PackedPicture) -> Void
    private let onSound: @Sendable (Data, UInt64) -> Void
    /// The screen and its size in points, whenever a recording begins.
    private let onScreen: @Sendable (CGDirectDisplayID, CGSize) -> Void
    /// The person ended the recording in the menu bar of macOS.
    private let onStoppedByPerson: @Sendable () -> Void

    private let queue = DispatchQueue(label: "selfremote.screen", qos: .userInteractive)
    private lazy var merger = ChangeMerger(
        delay: Limit.mergeDelay,
        schedule: { [queue = self.queue] delay, work in
            let work = Carried(value: work)
            queue.asyncAfter(deadline: .now() + delay) { work.value() }
        },
        apply: { [weak self] in self?.applyConditions() }
    )
    private var timer: DispatchSourceTimer?
    private var isWanted = false
    private var attempt = 0
    private var stream: SCStream?
    /// What the other side has chosen. The main screen as long as there is no wish, or when that screen is gone.
    private var wanted: CGDirectDisplayID?
    private var display = CGMainDisplayID()
    private var points = CGSize.zero
    private var pixels = CGSize.zero

    private var conditions = StreamConditions()
    private var plan: StreamPlan?
    private var showsPointer = true
    private var configuredPointer = true
    private var lastRemotePointer = -Double.infinity
    private var lastCongestion = -Double.infinity

    private var encoder: VideoEncoder?
    private var encoderNumber = 0
    private var canHevc = true
    private var latest: CVPixelBuffer?
    private var isLatestWaiting = false
    private var underway = 0
    private var needsKey = true
    private var lastKey = -Double.infinity
    private var lastFrame = 0.0
    private var refined = 0
    private var lastTimeUs: UInt64 = 0

    private let sound = SoundEncoder()
    private var isSoundOn = true
    private var canSound = true

    // For the line in the log.
    private var countSince = 0.0
    private var countedPictures = 0
    private var countedBytes = 0
    private var countedSize = (width: 0, height: 0)

    init(
        onPicture: @escaping @Sendable (PackedPicture) -> Void,
        onSound: @escaping @Sendable (Data, UInt64) -> Void,
        onScreen: @escaping @Sendable (CGDirectDisplayID, CGSize) -> Void,
        onStoppedByPerson: @escaping @Sendable () -> Void
    ) {
        self.onPicture = onPicture
        self.onSound = onSound
        self.onScreen = onScreen
        self.onStoppedByPerson = onStoppedByPerson
    }

    // MARK: - From outside, any thread

    func start() {
        queue.async { [self] in
            guard !isWanted else {
                needsKey = true
                onScreen(display, points)
                return
            }
            isWanted = true
            startTimer()
            open()
        }
    }

    func stop() {
        queue.async { [self] in
            isWanted = false
            timer?.cancel()
            timer = nil
            tearDown()
        }
    }

    func show(display next: CGDirectDisplayID) {
        queue.async { [self] in
            guard next != wanted else { return }
            wanted = next
            guard isWanted else { return }
            tearDown()
            open()
        }
    }

    /// Another main screen or another resolution.
    func screenChanged() {
        queue.async { [self] in
            guard isWanted else { return }
            tearDown()
            open()
        }
    }

    func requestKey() { queue.async { [self] in needsKey = true } }

    func resetConditions() {
        queue.async { [self] in
            let (tier, rtt) = (conditions.tier, conditions.rttMs)
            conditions = StreamConditions()
            (conditions.tier, conditions.rttMs) = (tier, rtt)
            merger.note()
        }
    }

    func setLink(_ tier: LinkTier, rttMs: Int) {
        queue.async { [self] in
            if conditions.tier != tier {
                conditions.budget = nil
                conditions.congestion = 0
            }
            conditions.tier = tier
            conditions.rttMs = rttMs
            merger.note()
        }
    }

    func setBudget(_ budget: RelayBudget?) {
        queue.async { [self] in
            guard conditions.tier != .lan else { return }
            conditions.budget = budget
            conditions.congestion = min(conditions.congestion, conditions.maxCongestion)
            merger.note()
        }
    }

    func setQuality(_ quality: ClientQuality) {
        queue.async { [self] in
            conditions.quality = quality
            merger.note()
        }
    }

    func noteCongestion() {
        queue.async { [self] in
            needsKey = true
            let now = Self.now()
            guard now - lastCongestion > Limit.congestionStep else { return }
            lastCongestion = now
            guard conditions.congestion < conditions.maxCongestion else { return }
            conditions.congestion += 1
            merger.note()
        }
    }

    /// While the other side moves the pointer it sees its own one; a second one in the picture would only lag behind.
    func noteRemotePointer() { queue.async { [self] in lastRemotePointer = Self.now() } }

    func setSound(_ isOn: Bool) { queue.async { [self] in isSoundOn = isOn } }

    // MARK: - Recording

    private static func now() -> Double { ProcessInfo.processInfo.systemUptime }

    private func open() {
        attempt += 1
        let number = attempt
        Task { [weak self] in
            var content: SCShareableContent?
            do {
                content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
            } catch {
                Self.note(.captureList, error)
            }
            let carried = Carried(value: content)
            self?.queue.async { [weak self] in self?.record(carried.value, attempt: number) }
        }
    }

    private func record(_ content: SCShareableContent?, attempt number: Int) {
        guard isWanted, attempt == number else { return }
        let all = content?.displays ?? []
        let main = CGMainDisplayID()
        guard let screen = all.first(where: { $0.displayID == wanted }) ?? all.first(where: { $0.displayID == main }) ?? all.first else {
            return retry()
        }
        display = screen.displayID
        let filter = SCContentFilter(display: screen, excludingWindows: [])
        let scale = CGFloat(max(1, filter.pointPixelScale))
        points = CGSize(width: screen.width, height: screen.height)
        pixels = CGSize(width: points.width * scale, height: points.height * scale)
        let plan = currentPlan()
        self.plan = plan
        configuredPointer = showsPointer

        let next = SCStream(filter: filter, configuration: configuration(plan), delegate: self)
        do {
            try next.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)
            if canSound, sound != nil { try next.addStreamOutput(self, type: .audio, sampleHandlerQueue: queue) }
        } catch {
            Self.note(.captureStart, error)
            return retry()
        }
        if canSound {
            if sound == nil { LogRecorder.shared.note(.problem(.sound, code: 0)) }
            sound?.onProblem = { LogRecorder.shared.note(.problem(.sound, code: $0)) }
        }
        LogRecorder.shared.note(.capture(true))
        startCount()
        stream = next
        needsKey = true
        onScreen(display, points)
        let carried = Carried(value: next)
        next.startCapture { [weak self] error in
            let hasFailed = error != nil
            if let error { Self.note(.captureStart, error) }
            guard let self else {
                carried.value.stopCapture { _ in }
                return
            }
            self.queue.async {
                if self.stream !== carried.value {
                    // Stopped in the meantime: only now there is something that can be stopped.
                    carried.value.stopCapture { _ in }
                } else if hasFailed {
                    // A Mac without a way to record sound still has a picture.
                    self.canSound = false
                    self.retry()
                }
            }
        }
    }

    private func retry() {
        tearDown()
        let number = attempt
        queue.asyncAfter(deadline: .now() + Limit.retry) { [weak self] in
            guard let self, self.isWanted, self.attempt == number, self.stream == nil else { return }
            self.open()
        }
    }

    private func tearDown() {
        // Answers that are still on their way belong to nobody now.
        attempt += 1
        if stream != nil { LogRecorder.shared.note(.capture(false)) }
        stream?.stopCapture { _ in }
        stream = nil
        dropEncoder()
        latest = nil
        plan = nil
    }

    private func configuration(_ plan: StreamPlan) -> SCStreamConfiguration {
        let how = SCStreamConfiguration()
        how.width = plan.width
        how.height = plan.height
        how.minimumFrameInterval = CMTime(value: 1, timescale: CMTimeScale(plan.fps))
        how.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
        how.colorSpaceName = CGColorSpace.sRGB
        how.colorMatrix = kCVImageBufferYCbCrMatrix_ITU_R_709_2
        how.scalesToFit = true
        how.captureResolution = .best
        how.queueDepth = 6
        how.showsCursor = showsPointer
        if canSound, sound != nil {
            how.capturesAudio = true
            how.excludesCurrentProcessAudio = true
            how.sampleRate = SoundEncoder.sampleRate
            how.channelCount = SoundEncoder.channels
        }
        return how
    }

    // MARK: - Adapting

    private func currentPlan() -> StreamPlan {
        var plan = StreamPolicy.plan(screenWidth: Int(pixels.width), screenHeight: Int(pixels.height), conditions)
        plan.isHevc = plan.isHevc && canHevc
        return plan
    }

    /// Reached at most every 200 ms. The recording goes on, only its settings change.
    private func applyConditions() {
        guard let stream, let old = plan else { return }
        let next = currentPlan()
        plan = next
        sound?.setBitrate(conditions.tier == .lan ? 128_000 : conditions.tier == .direct ? 96_000 : 64_000)
        if (next.width, next.height, next.fps) != (old.width, old.height, old.fps) || configuredPointer != showsPointer {
            configuredPointer = showsPointer
            stream.updateConfiguration(configuration(next)) { _ in }
        }
        if next != old { applyRate(next) }
        // Another size arrives with the next picture, another format has to be started here.
        if next.isHevc != old.isHevc { needsKey = true }
    }

    private func applyRate(_ plan: StreamPlan) {
        encoder?.setRate(bitrate: plan.bitrate, peakBytesPerSecond: plan.peakBytesPerSecond, fps: plan.fps)
    }

    private func startTimer() {
        let timer = DispatchSource.makeTimerSource(queue: queue)
        timer.schedule(deadline: .now() + Limit.tick, repeating: Limit.tick, leeway: .milliseconds(20))
        timer.setEventHandler { [weak self] in self?.tick() }
        timer.resume()
        self.timer = timer
    }

    private static func note(_ kind: LogEvent.Problem, _ error: any Error) {
        LogRecorder.shared.note(.problem(kind, code: (error as NSError).code))
    }

    private func startCount() { (countSince, countedPictures, countedBytes) = (Self.now(), 0, 0) }

    /// A screen that stands still sends nothing, and then there is nothing to write down.
    private func reportCount(_ now: Double) {
        let seconds = now - countSince
        guard seconds >= Limit.reportEvery else { return }
        if countedPictures > 0 {
            LogRecorder.shared.note(.picture(
                fps: Int((Double(countedPictures) / seconds).rounded()), width: countedSize.width, height: countedSize.height,
                kbps: Int(Double(countedBytes) * 8 / 1000 / seconds), rtt: conditions.rttMs))
        }
        startCount()
    }

    private func tick() {
        let now = Self.now()
        reportCount(now)
        let shows = now - lastRemotePointer > Limit.pointerRest
        if shows != showsPointer {
            showsPointer = shows
            merger.note()
        }
        if conditions.congestion > 0, now - lastCongestion > Limit.congestionRest {
            conditions.congestion -= 1
            lastCongestion = now
            merger.note()
        }
        guard let latest, underway == 0 else { return }
        if needsKey, mayKey(now) {
            encode(latest)
        } else if refined < Limit.refinePasses, now - lastFrame > Limit.refineAfter {
            // Nothing moves: the same picture again makes small text sharp on a slow line.
            refined += 1
            encode(latest)
        }
    }

    // MARK: - Packing

    private func take(_ buffer: CVPixelBuffer) {
        latest = buffer
        lastFrame = Self.now()
        refined = 0
        guard underway < Limit.picturesUnderway else {
            isLatestWaiting = true
            return
        }
        encode(buffer)
    }

    private func mayKey(_ now: Double) -> Bool { now - lastKey > (conditions.tier == .relay ? 1.5 : 0.4) }

    private func encode(_ buffer: CVPixelBuffer) {
        guard let plan else { return }
        let (width, height) = (CVPixelBufferGetWidth(buffer), CVPixelBufferGetHeight(buffer))
        var isNew = false
        if encoder == nil || encoder?.width != width || encoder?.height != height || encoder?.isHevc != plan.isHevc {
            dropEncoder()
            guard makeEncoder(width: width, height: height, plan) else { return }
            isNew = true
        }
        guard let encoder else { return }

        let now = Self.now()
        let asKey = isNew || (needsKey && mayKey(now))
        let timeUs = max(lastTimeUs + 1, Self.timeUs())
        let number = encoderNumber
        let (isHevc, size) = (encoder.isHevc, Self.reported(points))
        underway += 1
        let isAccepted = encoder.encode(buffer, timeUs: timeUs, asKey: asKey) { [weak self] picture in
            self?.queue.async { [weak self] in
                guard let self, self.encoderNumber == number else { return }
                self.finished(picture, isHevc: isHevc, timeUs: timeUs, size: size)
            }
        }
        guard isAccepted else {
            // For example after the computer slept: the next picture starts a new one.
            dropEncoder()
            return
        }
        lastTimeUs = timeUs
        if asKey {
            needsKey = false
            lastKey = now
        }
    }

    private func finished(_ picture: VideoEncoder.Picture?, isHevc: Bool, timeUs: UInt64, size: (UInt16, UInt16)) {
        underway -= 1
        if let picture {
            countedPictures += 1
            countedBytes += picture.data.count
            if let encoder { countedSize = (encoder.width, encoder.height) }
            if picture.data.count < Limit.refineDone, !isLatestWaiting { refined = Limit.refinePasses }
            onPicture(PackedPicture(data: picture.data, isKey: picture.isKey, isHevc: isHevc,
                                    timeUs: timeUs, width: size.0, height: size.1))
        }
        if isLatestWaiting, let latest {
            isLatestWaiting = false
            encode(latest)
        }
    }

    private func makeEncoder(width: Int, height: Int, _ plan: StreamPlan) -> Bool {
        let onProblem: @Sendable (Int) -> Void = { LogRecorder.shared.note(.problem(.encoder, code: $0)) }
        encoder = VideoEncoder(width: width, height: height, isHevc: plan.isHevc, onProblem: onProblem)
        if encoder == nil, plan.isHevc {
            canHevc = false
            self.plan?.isHevc = false
            encoder = VideoEncoder(width: width, height: height, isHevc: false, onProblem: onProblem)
        }
        applyRate(plan)
        return encoder != nil
    }

    private func dropEncoder() {
        encoder = nil
        encoderNumber += 1
        underway = 0
        isLatestWaiting = false
        needsKey = true
    }

    private static func timeUs() -> UInt64 { DispatchTime.now().uptimeNanoseconds / 1000 }

    /// Viewers count in half points, independent of how large the picture is packed.
    private static func reported(_ points: CGSize) -> (UInt16, UInt16) {
        let double = { (length: CGFloat) in UInt16(min(65_534, max(2, Int((length * 2).rounded()) & ~1))) }
        return (double(points.width), double(points.height))
    }
}

extension ScreenStream: SCStreamOutput {
    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard stream === self.stream, sample.isValid else { return }
        switch type {
        case .screen:
            guard Self.isComplete(sample), let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
            take(buffer)
        case .audio:
            guard isSoundOn, let sound else { return }
            let timeUs = Self.timeUs()
            for packet in sound.take(sample) { onSound(packet, timeUs) }
        default:
            break
        }
    }

    private static func isComplete(_ sample: CMSampleBuffer) -> Bool {
        guard let list = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let raw = list.first?[.status] as? Int, let status = SCFrameStatus(rawValue: raw) else { return false }
        return status == .complete || status == .started
    }
}

extension ScreenStream: SCStreamDelegate {
    func stream(_ stream: SCStream, didStopWithError error: any Error) {
        let isByPerson = (error as NSError).code == Limit.userStopped
        Self.note(.captureStopped, error)
        let ended = Carried(value: stream)
        queue.async { [self] in
            guard self.stream === ended.value else { return }
            if isByPerson {
                isWanted = false
                tearDown()
                onStoppedByPerson()
            } else if isWanted {
                retry()
            }
        }
    }
}
