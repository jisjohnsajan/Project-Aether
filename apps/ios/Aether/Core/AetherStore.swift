//
//  AetherStore.swift
//  Aether — the app's single observable state machine
//
//  Owns the AetherCore handle (created once at boot, rooted under
//  Application Support), publishes all UI state, runs the 0.25 s poll timer
//  while a session is active, and translates engine events into UI state.
//
//  Memory-conscious notes (iPhone XR class: A12, 3 GB):
//  * The FPS sample buffer is capped at 120 entries (30 s at poll cadence).
//  * The event log is capped at 200 lines.
//  * Session start/stop are dispatched off the main actor (they are engine
//    state transitions); every other call is a cheap, documented non-blocker.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import Foundation
import SwiftUI

// MARK: - Log line

struct LogLine: Identifiable, Equatable, Sendable {
    let id = UUID()
    let date = Date()
    let level: String
    let message: String
}

// MARK: - AetherStore

@MainActor
final class AetherStore: ObservableObject {

    // MARK: Phases

    enum AppPhase: Equatable {
        case booting
        case ready
        case failed(String)
    }

    enum SessionPhase: Equatable {
        case idle
        case starting
        case running
        case paused
        case stopping
        /// AETHER_ERR_UNAVAILABLE from the core — engine not present.
        case unavailable(String)
        case failed(String)

        var isActive: Bool {
            switch self {
            case .starting, .running, .paused, .stopping: return true
            case .idle, .unavailable, .failed: return false
            }
        }

        var allowsInput: Bool { self == .running }
    }

    // MARK: Published state

    @Published private(set) var appState: AppPhase = .booting
    @Published private(set) var coreVersion: String = "—"
    @Published private(set) var doctor: DoctorReport = .empty

    @Published private(set) var engines: [EngineInfo] = []
    @Published var selectedEngineId: Int32 = AetherEngineId.native.rawValue
    @Published private(set) var worlds: [WorldDescriptor] = []
    @Published var selectedWorldId: String?

    @Published private(set) var settings: Settings = .defaults
    @Published private(set) var controlProfileName: String = ControlProfile.defaultName
    @Published private(set) var controlProfile: ControlProfile = .defaultProfile()

    @Published private(set) var perf: PerfSnapshot = .zero
    @Published private(set) var fpsSamples: [Double] = []       // capped ring
    @Published private(set) var eventLog: [LogLine] = []        // capped log

    @Published private(set) var sessionPhase: SessionPhase = .idle
    @Published var sessionVisible = false
    @Published var showPerfOverlay = true

    /// Last user-facing failure (drives the global alert in RootView).
    @Published var lastUserError: String?

    // MARK: Private

    private let core: AetherCore?
    private var pollTimer: Timer?
    private static let pollInterval: TimeInterval = 0.25
    private static let maxFpsSamples = 120
    private static let maxLogLines = 200
    private static let maxDrainsPerTick = 32

    // MARK: Init

    init() {
        do {
            let core = try AetherCore(root: AetherStore.defaultRoot())
            self.core = core
            // The handler closure is non-Sendable, formed in this MainActor
            // context, so it inherits MainActor isolation — matching the
            // bridge, which delivers on the main queue.
            core.setEventHandler { [weak self] raw in
                self?.handleRawEngineEvent(raw)
            }
            refreshAll()
            appState = .ready
        } catch {
            self.core = nil
            appState = .failed(AetherStore.describe(error))
        }
    }

    deinit {
        pollTimer?.invalidate()
    }

    /// <app-support>/Aether — aether_app_create builds the tree if missing.
    private static func defaultRoot() -> URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory,
                                             in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return base.appendingPathComponent("Aether", isDirectory: true)
    }

    // MARK: Boot-time refresh

    private func refreshAll() {
        guard let core else { return }
        do { coreVersion = try core.version() } catch { appendLog("error", describe(error)) }
        do { doctor = DoctorReport.parse(try core.doctorJSON()) } catch { appendLog("warn", describe(error)) }
        do {
            engines = try core.engines()
            if !engines.isEmpty, !engines.contains(where: { $0.id == selectedEngineId }) {
                selectedEngineId = engines[0].id
            }
        } catch { appendLog("error", describe(error)) }
        do {
            worlds = try core.listWorlds()
            selectedWorldId = mostRecentWorld?.id
        } catch { appendLog("warn", describe(error)) }
        do { settings = try core.getSettings() } catch { appendLog("warn", describe(error)) }
        do {
            let names = try core.controlProfileNames()
            controlProfileName = names.first ?? ControlProfile.defaultName
        } catch {
            controlProfileName = ControlProfile.defaultName
            appendLog("warn", describe(error))
        }
        do {
            controlProfile = try core.controlProfile(name: controlProfileName)
        } catch {
            controlProfile = .defaultProfile()
            appendLog("warn", "Using built-in default control layout (\(describe(error)))")
        }
    }

    // MARK: Derived helpers

    var mostRecentWorld: WorldDescriptor? {
        worlds.max { a, b in
            (a.lastPlayedUnix ?? a.createdUnix ?? 0) < (b.lastPlayedUnix ?? b.createdUnix ?? 0)
        }
    }

    var selectedEngine: EngineInfo? {
        engines.first { $0.id == selectedEngineId }
    }

    // MARK: Error plumbing

    private static func describe(_ error: Error) -> String {
        if let aether = error as? AetherError {
            return "\(aether.code): \(aether.message)"
        }
        return String(describing: error)
    }

    private func fail(_ error: Error) {
        lastUserError = AetherStore.describe(error)
        appendLog("error", AetherStore.describe(error))
    }

    private func appendLog(_ level: String, _ message: String) {
        eventLog.append(LogLine(level: level, message: message))
        if eventLog.count > AetherStore.maxLogLines {
            eventLog.removeFirst(eventLog.count - AetherStore.maxLogLines)
        }
    }

    // MARK: Worlds

    func reloadWorlds() {
        guard let core else { return }
        do {
            worlds = try core.listWorlds()
            if let selected = selectedWorldId, !worlds.contains(where: { $0.id == selected }) {
                selectedWorldId = mostRecentWorld?.id
            }
        } catch { fail(error) }
    }

    @discardableResult
    func createWorld(name: String, gameMode: GameMode, seed: Int64?) -> Bool {
        guard let core else { fail(AetherError(status: AetherStatusCode.generic.rawValue, message: "Core unavailable")); return false }
        do {
            let world = try core.createWorld(CreateWorldRequest(name: name, gameMode: gameMode, seed: seed))
            reloadWorlds()
            selectedWorldId = world.id
            return true
        } catch { fail(error); return false }
    }

    func deleteWorld(_ world: WorldDescriptor) {
        guard let core else { return }
        do {
            try core.deleteWorld(id: world.id)
            reloadWorlds()
        } catch { fail(error) }
    }

    func backupWorld(_ world: WorldDescriptor) {
        guard let core else { return }
        do {
            try core.backupWorld(id: world.id)
            appendLog("info", "Backup queued for \"\(world.name)\"")
            reloadWorlds()
        } catch { fail(error) }
    }

    // MARK: Settings & control profile

    func saveSettings(_ newSettings: Settings) {
        guard let core else { return }
        do {
            try core.saveSettings(newSettings)
            settings = newSettings
        } catch { fail(error) }
    }

    func saveControlProfile(_ profile: ControlProfile) {
        guard let core else { return }
        do {
            try core.saveControlProfile(profile)
            controlProfile = profile
        } catch { fail(error) }
    }

    func resetControlProfile() {
        guard let core else { return }
        do {
            try core.resetControlProfile(name: controlProfileName)
            controlProfile = try core.controlProfile(name: controlProfileName)
        } catch { fail(error) }
    }

    /// Used by the Controls editor's Save: persists the layout AND the
    /// input settings that live alongside it (sensitivity, handedness).
    func saveControlProfileAndInput(_ profile: ControlProfile,
                                    sensitivity: Double,
                                    handedness: Handedness) {
        saveControlProfile(profile)
        var updated = settings
        updated.input.sensitivity = sensitivity
        updated.input.handedness = handedness
        saveSettings(updated)
    }

    // MARK: Session control

    func presentSession() {
        if selectedWorldId == nil { selectedWorldId = mostRecentWorld?.id }
        sessionVisible = true
    }

    func startSession() {
        guard let core else {
            sessionPhase = .failed("Core unavailable")
            return
        }
        guard sessionPhase == .idle else { return }

        sessionPhase = .starting
        appendLog("info", "Starting session (engine \(selectedEngineId))")

        let engineId = selectedEngineId
        let renderDistance = settings.graphics.renderDistance
        let worldId = selectedWorldId ?? mostRecentWorld?.id
        let config = SessionConfig(worldId: worldId, renderDistance: renderDistance)

        // Session start is an engine state transition — keep it off the main
        // actor. AetherCore serializes all calls internally.
        Task.detached(priority: .userInitiated) { [weak self] in
            do {
                try core.sessionStart(engineId: engineId, config: config)
                await MainActor.run { self?.sessionDidStart() }
            } catch {
                let status = (error as? AetherError)?.status
                let message = AetherStore.describe(error)
                await MainActor.run { self?.sessionDidFail(status: status, message: message) }
            }
        }
    }

    private func sessionDidStart() {
        ensurePolling()
    }

    private func sessionDidFail(status: Int32?, message: String) {
        stopPolling()
        if status == AetherStatusCode.unavailable.rawValue {
            // AETHER_ERR_UNAVAILABLE: engine or feature absent in this build.
            sessionPhase = .unavailable(message)
        } else {
            sessionPhase = .failed(message)
        }
        appendLog("error", message)
    }

    func pauseSession() {
        guard let core, sessionPhase == .running else { return }
        do {
            try core.sessionPause()
            sessionPhase = .paused
        } catch { fail(error) }
    }

    func resumeSession() {
        guard let core, sessionPhase == .paused else { return }
        do {
            try core.sessionResume()
            sessionPhase = .running
        } catch { fail(error) }
    }

    func stopSession() {
        guard let core else {
            sessionPhase = .idle
            sessionVisible = false
            return
        }
        guard sessionPhase.isActive else {
            sessionPhase = .idle
            sessionVisible = false
            return
        }
        sessionPhase = .stopping
        Task.detached(priority: .userInitiated) { [weak self] in
            try? core.sessionStop()
            await MainActor.run { self?.sessionEnded(reason: "stopped by user") }
        }
    }

    private func sessionEnded(reason: String) {
        stopPolling()
        sessionPhase = .idle
        sessionVisible = false
        appendLog("info", "Session ended: \(reason)")
        // World size/last-played may have changed.
        reloadWorlds()
    }

    // MARK: Poll timer

    private func ensurePolling() {
        guard pollTimer == nil else { return }
        let timer = Timer(timeInterval: AetherStore.pollInterval, repeats: true) { [weak self] _ in
            // The timer runs on the main run loop (see .common below); the
            // hop makes the MainActor isolation explicit and exact.
            MainActor.assumeIsolated {
                self?.pollTick()
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        pollTimer = timer
    }

    private func stopPolling() {
        pollTimer?.invalidate()
        pollTimer = nil
    }

    private func pollTick() {
        guard sessionPhase.isActive else {
            stopPolling()
            return
        }
        guard let core else { return }
        do {
            perf = try core.perfSnapshot()
            pushSample(perf.fps)
        } catch {
            appendLog("debug", describe(error))
        }
        // The C callback is the primary event channel; we still drain the
        // poll queue each tick so nothing accumulates on the core side
        // (aether_poll_event exists exactly for that). Events may
        // consequently arrive through both channels; the state they carry
        // is applied idempotently (log lines may occasionally duplicate).
        var drained = 0
        while drained < AetherStore.maxDrainsPerTick {
            // pollEvent() answers nil when the queue is empty (and try?
            // flattens its String?/throwing result), so this drains until
            // empty or error — both terminate the loop.
            guard let json = try? core.pollEvent() else { break }
            drained += 1
            handleEngineEvent(AetherEvent.parsePoll(json: json))
        }
    }

    private func pushSample(_ fps: Double) {
        // Only the steady poll cadence pushes samples (not per-frame events)
        // so the chart's x-axis stays regular.
        fpsSamples.append(fps)
        if fpsSamples.count > AetherStore.maxFpsSamples {
            fpsSamples.removeFirst(fpsSamples.count - AetherStore.maxFpsSamples)
        }
    }

    // MARK: Engine events

    private func handleRawEngineEvent(_ raw: RawEngineEvent) {
        handleEngineEvent(AetherEvent.parse(kind: raw.kind, rawJSON: raw.payload))
    }

    private func handleEngineEvent(_ event: AetherEvent) {
        switch event.payload {
        case .log(let level, let message):
            appendLog(level, message)
        case .state(let status):
            applyEngineState(status)
        case .frame(let snapshot):
            perf = snapshot
        case .worldSaved(let worldId):
            appendLog("info", "World saved: \(worldId)")
            reloadWorlds()
        case .error(let message):
            appendLog("error", message)
        case .exit(let reason):
            sessionEnded(reason: reason)
        case .raw(let text):
            appendLog("debug", text)
        }
    }

    private func applyEngineState(_ status: String) {
        switch status.lowercased() {
        case "starting":
            sessionPhase = .starting
            ensurePolling()
        case "running":
            sessionPhase = .running
            ensurePolling()
        case "paused":
            sessionPhase = .paused
        case "stopping":
            sessionPhase = .stopping
        case "stopped":
            sessionEnded(reason: "engine reported Stopped")
        default:
            appendLog("debug", "engine state: \(status)")
        }
    }

    // MARK: Input forwarding (hot paths — errors are swallowed deliberately
    // to avoid log spam at input frequency; a bad state shows in the log at
    // the next poll)

    func sendLookDelta(dx: Double, dy: Double) {
        guard let core, sessionPhase.allowsInput else { return }
        try? core.sendLook(dx: Float(dx), dy: Float(dy))
    }

    func sendMove(x: Double, y: Double) {
        guard let core, sessionPhase.allowsInput else { return }
        try? core.sendMove(x: Float(x), y: Float(y))
    }

    /// Sends a touch with an explicit, stable pointer id. Normalization to
    /// the 0–1 screen space (origin top-left) happens here.
    func sendTouchAt(_ phase: AetherTouchPhase, normalizedX: Double, normalizedY: Double, pointerId: Int64) {
        guard let core, sessionPhase.allowsInput else { return }
        let nx = min(max(normalizedX, 0), 1)
        let ny = min(max(normalizedY, 0), 1)
        try? core.sendTouch(phase: phase, x: Float(nx), y: Float(ny), pointerId: pointerId)
    }

    func sendKey(_ keycode: String, pressed: Bool) {
        guard let core, sessionPhase.allowsInput else { return }
        try? core.sendKey(keycode, pressed: pressed)
    }

    // MARK: Virtual control helpers

    /// Stable pointer ids: 1 = joystick, 2 = look surface, 1000+ = action
    /// slots (index in ControlAction.allCases keeps ids deterministic).
    func pointerId(for action: ControlAction) -> Int64 {
        let slot = ControlAction.allCases.firstIndex(of: action) ?? ControlAction.allCases.count
        return Int64(1000 + slot)
    }

    /// Button press: forwards the touch event AND the logical key press.
    /// The exact dedup policy (touch vs. key stream) is finalized by the
    /// core's control layer at the engine-integration milestone.
    func buttonPressed(_ spec: ButtonSpec, normalizedX: Double, normalizedY: Double) {
        sendTouchAt(.start, normalizedX: normalizedX, normalizedY: normalizedY,
                    pointerId: pointerId(for: spec.action))
        if let key = spec.action.keycode {
            sendKey(key, pressed: true)
        }
    }

    func buttonReleased(_ spec: ButtonSpec, normalizedX: Double, normalizedY: Double) {
        sendTouchAt(.end, normalizedX: normalizedX, normalizedY: normalizedY,
                    pointerId: pointerId(for: spec.action))
        if let key = spec.action.keycode {
            sendKey(key, pressed: false)
        }
    }
}
