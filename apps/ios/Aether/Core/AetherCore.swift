//
//  AetherCore.swift
//  Aether — typed Swift wrapper over the shared Rust core's C ABI
//
//  Every aether_* symbol below is declared in
//  ../../platform/include/aether.h (imported via
//  Aether/Aether-Bridging-Header.h). Match that header exactly.
//
//  Conventions (from aether.h):
//  * App handles are opaque int64_t values; 0 is never valid.
//  * Rich data crosses as UTF-8 JSON; string out-params are allocated by
//    the core and must be released with aether_free_string (owned by the
//    caller after return).
//  * Every function returns a status; callers must check it.
//  * The event callback fires on an engine-owned thread — never block there.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import Foundation

// MARK: - Status / error types

/// Mirror of `aether_status` (plain int32_t on the wire).
enum AetherStatusCode: Int32, Sendable {
    case ok = 0               // AETHER_OK
    case generic = 1           // AETHER_ERR_GENERIC
    case invalidArgument = 2    // AETHER_ERR_INVALID_ARG
    case unavailable = 3        // AETHER_ERR_UNAVAILABLE (engine/feature absent)
    case badState = 4           // AETHER_ERR_BAD_STATE
    case io = 5                 // AETHER_ERR_IO

    var label: String {
        switch self {
        case .ok: return "AETHER_OK"
        case .generic: return "AETHER_ERR_GENERIC"
        case .invalidArgument: return "AETHER_ERR_INVALID_ARG"
        case .unavailable: return "AETHER_ERR_UNAVAILABLE"
        case .badState: return "AETHER_ERR_BAD_STATE"
        case .io: return "AETHER_ERR_IO"
        }
    }
}

/// Error surfaced by any FFI call: carries the aether_status, its symbolic
/// code, and the thread-local message read from aether_last_error.
struct AetherError: Error, LocalizedError, Sendable {
    let status: Int32
    let code: String
    let message: String

    init(status: Int32, code: String? = nil, message: String) {
        self.status = status
        if let code {
            self.code = code
        } else if let known = AetherStatusCode(rawValue: status) {
            self.code = known.label
        } else {
            self.code = "AETHER_ERR_\(status)"
        }
        self.message = message
    }

    var errorDescription: String? { "\(code): \(message)" }

    var isUnavailable: Bool { status == AetherStatusCode.unavailable.rawValue }
}

// MARK: - Small ABI mirrors

/// Mirror of `aether_touch_phase` (plain int32_t params in the ABI).
enum AetherTouchPhase: Int32, Sendable {
    case start = 0   // AETHER_TOUCH_START
    case move = 1    // AETHER_TOUCH_MOVE
    case end = 2     // AETHER_TOUCH_END
    case cancel = 3  // AETHER_TOUCH_CANCEL
}

/// Mirror of `aether_engine_id`.
enum AetherEngineId: Int32, CaseIterable, Sendable {
    case native = 0  // AETHER_ENGINE_NATIVE
    case java = 1    // AETHER_ENGINE_JAVA
    case test = 2    // AETHER_ENGINE_TEST
}

// MARK: - Event callback plumbing

/// One raw engine event as it crossed the C callback (kind + optional JSON).
/// Copied out of the C world *before* leaving the trampoline — the payload
/// pointer is only valid for the duration of the callback.
struct RawEngineEvent: Sendable {
    let kind: Int32
    let payload: String?
}

/// Receiver for events on the main queue. Deliberately @unchecked Sendable:
/// the only mutable state (`onEvent`) is touched exclusively on the main
/// queue, and the class is referenced (via an Unmanaged retained opaque
/// pointer) from an engine-owned thread for the lifetime of the app handle.
@MainActor
final class AetherEventBridge: @unchecked Sendable {
    var onEvent: ((RawEngineEvent) -> Void)?

    func receive(_ event: RawEngineEvent) {
        onEvent?(event)
    }
}

/// Top-level, capture-free C-compatible trampoline — this is what is handed
/// to aether_session_start as the aether_event_callback. Global functions
/// convert to @convention(c) function pointers; closures would not.
///
/// Contract (aether.h): called on an engine-owned thread, must never block;
/// `json_payload` is valid only during the call and may be NULL.
func aetherEventTrampoline(kind: Int32,
                           payload: UnsafePointer<CChar>?,
                           user: UnsafeMutableRawPointer?) {
    guard let user else { return }
    let bridge = Unmanaged<AetherEventBridge>.fromOpaque(user).takeUnretainedValue()
    let event = RawEngineEvent(kind: kind, payload: payload.map { String(cString: $0) })
    // Hop to the main queue before touching any app state. We know we are on
    // the main thread inside this dispatch, so assumeIsolated is exact.
    DispatchQueue.main.async {
        MainActor.assumeIsolated {
            bridge.receive(event)
        }
    }
}

// MARK: - AetherCore

/// Thread-safe owner of one `aether_app_create` handle.
///
/// Calls are serialized with a recursive lock (aether.h promises no call
/// blocks longer than a state transition, but session start/stop ARE state
/// transitions, so the store dispatches those off the main actor while all
/// calls remain serialized here).
final class AetherCore: @unchecked Sendable {

    private var handle: Int64
    private let lock = NSRecursiveLock()
    private let bridge: AetherEventBridge
    private let bridgeOpaque: UnsafeMutableRawPointer

    // MARK: Lifecycle

    init(root: URL) throws {
        let bridge = AetherEventBridge()
        self.bridge = bridge
        // Retain the bridge for the lifetime of the app handle; released in
        // deinit AFTER aether_app_destroy returns (destroy stops any session
        // first, per aether.h, so no callback can fire after that point).
        self.bridgeOpaque = Unmanaged.passRetained(bridge).toOpaque()

        let path = root.path
        var created: Int64 = 0
        path.withCString { cPath in
            created = aether_app_create(cPath)
        }
        guard created != 0 else {
            // Failing class init does not run deinit — release manually.
            Unmanaged<AetherEventBridge>.fromOpaque(bridgeOpaque).release()
            throw AetherError(status: AetherStatusCode.generic.rawValue,
                              message: "aether_app_create failed: \(AetherCore.lastErrorText())")
        }
        self.handle = created
    }

    /// Plain C calls that never escape `self` are safe in deinit. Order
    /// matters: destroy first (it stops any session), then release the
    /// bridge the trampoline may still reference.
    deinit {
        if handle != 0 {
            aether_app_destroy(handle)
            handle = 0
        }
        Unmanaged<AetherEventBridge>.fromOpaque(bridgeOpaque).release()
    }

    /// Registers the store's event sink. Must be called before the first
    /// aether_session_start; the handler runs on the main queue.
    @MainActor
    func setEventHandler(_ handler: @escaping (RawEngineEvent) -> Void) {
        bridge.onEvent = handler
    }

    // MARK: - Primitives

    /// Reads the thread-local aether_last_error (must be called on the same
    /// thread, immediately after the failing call).
    static func lastErrorText() -> String {
        var out: UnsafeMutablePointer<CChar>? = nil
        let status = aether_last_error(&out)
        guard status == AetherStatusCode.ok.rawValue, let out else {
            return "no further detail (aether_last_error status \(status))"
        }
        defer { aether_free_string(out) }
        return String(cString: out)
    }

    private func check(_ status: Int32) throws {
        guard status == AetherStatusCode.ok.rawValue else {
            throw AetherError(status: status, message: AetherCore.lastErrorText())
        }
    }

    /// Runs `perform`, checks its status, copies the out-string, and frees
    /// the core-owned allocation with aether_free_string.
    private func readString(_ context: String,
                            _ perform: (UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32) throws -> String {
        var out: UnsafeMutablePointer<CChar>? = nil
        let status = perform(&out)
        try check(status)
        guard let cString = out else { return "" }
        defer { aether_free_string(cString) }   // return value computed first
        return String(cString: cString)
    }

    private func readData(_ context: String,
                          _ perform: (UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32) throws -> Data {
        let text = try readString(context, perform)
        guard let data = text.data(using: .utf8) else {
            throw AetherError(status: AetherStatusCode.generic.rawValue,
                              message: "\(context): payload is not valid UTF-8")
        }
        return data
    }

    private func decode<T: Decodable>(_ type: T.Type, from data: Data, context: String) throws -> T {
        do {
            return try AetherJSON.decoder.decode(T.self, from: data)
        } catch {
            throw AetherError(status: AetherStatusCode.generic.rawValue,
                              message: "\(context): JSON decode failed (\(error))")
        }
    }

    private func jsonCall<T: Decodable>(_ context: String,
                                        _ perform: (UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32) throws -> T {
        try decode(T.self, from: try readData(context, perform), context: context)
    }

    // MARK: - Diagnostics

    func version() throws -> String {
        lock.lock(); defer { lock.unlock() }
        return try readString("aether_version") { out in aether_version(out) }
    }

    func doctorJSON() throws -> String {
        lock.lock(); defer { lock.unlock() }
        return try readString("aether_doctor") { aether_doctor(handle, $0) }
    }

    // MARK: - Engines & session

    func engines() throws -> [EngineInfo] {
        lock.lock(); defer { lock.unlock() }
        return try jsonCall("aether_engine_list") { aether_engine_list(handle, $0) }
    }

    func sessionStart(engineId: Int32, config: SessionConfig) throws {
        lock.lock(); defer { lock.unlock() }
        let data = try AetherJSON.encoder.encode(config)
        let json = String(data: data, encoding: .utf8) ?? "{}"
        var status: Int32 = 0
        json.withCString { cJson in
            status = aether_session_start(handle, engineId, cJson,
                                          aetherEventTrampoline, bridgeOpaque)
        }
        try check(status)
    }

    func sessionPause() throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_session_pause(handle))
    }

    func sessionResume() throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_session_resume(handle))
    }

    func sessionStop() throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_session_stop(handle))
    }

    // MARK: - Input (only valid while a session is Running or Paused)

    /// Screen-normalized coordinates (0.0–1.0, origin top-left).
    func sendTouch(phase: AetherTouchPhase, x: Float, y: Float, pointerId: Int64) throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_send_touch(handle, phase.rawValue, x, y, pointerId))
    }

    func sendKey(_ keycode: String, pressed: Bool) throws {
        lock.lock(); defer { lock.unlock() }
        var status: Int32 = 0
        keycode.withCString { cKey in
            status = aether_send_key(handle, cKey, pressed ? 1 : 0)
        }
        try check(status)
    }

    func sendLook(dx: Float, dy: Float) throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_send_look(handle, dx, dy))
    }

    /// Virtual joystick vector; the core clamps to the unit circle.
    func sendMove(x: Float, y: Float) throws {
        lock.lock(); defer { lock.unlock() }
        try check(aether_send_move(handle, x, y))
    }

    // MARK: - Performance & events

    func perfSnapshot() throws -> PerfSnapshot {
        lock.lock(); defer { lock.unlock() }
        var c = aether_perf_snapshot_t()
        try check(aether_perf_snapshot(handle, &c))
        return PerfSnapshot(c: c)
    }

    /// Drains one queued engine event (aether_poll_event). Returns nil when
    /// the queue is empty (the core answers AETHER_ERR_UNAVAILABLE, which is
    /// success-as-drained here, not an error).
    func pollEvent() throws -> String? {
        lock.lock(); defer { lock.unlock() }
        var out: UnsafeMutablePointer<CChar>? = nil
        let status = aether_poll_event(handle, &out)
        if status == AetherStatusCode.unavailable.rawValue {
            return nil
        }
        try check(status)
        guard let cString = out else { return nil }
        defer { aether_free_string(cString) }
        return String(cString: cString)
    }

    // MARK: - Worlds

    func listWorlds() throws -> [WorldDescriptor] {
        lock.lock(); defer { lock.unlock() }
        return try jsonCall("aether_list_worlds") { aether_list_worlds(handle, $0) }
    }

    func createWorld(_ request: CreateWorldRequest) throws -> WorldDescriptor {
        lock.lock(); defer { lock.unlock() }
        let data = try AetherJSON.encoder.encode(request)
        let json = String(data: data, encoding: .utf8) ?? "{}"
        let out = try readData("aether_create_world") { out in
            var status: Int32 = 0
            json.withCString { cJson in
                status = aether_create_world(handle, cJson, out)
            }
            return status
        }
        return try decode(WorldDescriptor.self, from: out, context: "aether_create_world")
    }

    func deleteWorld(id: String) throws {
        lock.lock(); defer { lock.unlock() }
        var status: Int32 = 0
        id.withCString { cId in status = aether_delete_world(handle, cId) }
        try check(status)
    }

    func backupWorld(id: String) throws {
        lock.lock(); defer { lock.unlock() }
        var status: Int32 = 0
        id.withCString { cId in status = aether_backup_world(handle, cId) }
        try check(status)
    }

    // MARK: - Control profiles

    /// The list call may answer with profile names ("["default"]") or with
    /// full profile objects (the header does not pin the shape) — accept
    /// either, preferring the names form.
    func controlProfileNames() throws -> [String] {
        lock.lock(); defer { lock.unlock() }
        let perform: (UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 = { out in
            aether_list_control_profiles(handle, out)
        }
        do {
            return try jsonCall([String].self, "aether_list_control_profiles", perform)
        } catch let error as AetherError {
            if let profiles = try? jsonCall([ControlProfile].self, "aether_list_control_profiles", perform) {
                return profiles.map(\.name)
            }
            throw error
        }
    }

    func controlProfile(name: String) throws -> ControlProfile {
        lock.lock(); defer { lock.unlock() }
        var status: Int32 = 0
        let out = try readData("aether_get_control_profile") { out in
            name.withCString { cName in
                status = aether_get_control_profile(handle, cName, out)
            }
            return status
        }
        return try decode(ControlProfile.self, from: out, context: "aether_get_control_profile")
    }

    func saveControlProfile(_ profile: ControlProfile) throws {
        lock.lock(); defer { lock.unlock() }
        let data = try AetherJSON.encoder.encode(profile)
        let json = String(data: data, encoding: .utf8) ?? "{}"
        var status: Int32 = 0
        json.withCString { cJson in
            status = aether_save_control_profile(handle, cJson)
        }
        try check(status)
    }

    func resetControlProfile(name: String) throws {
        lock.lock(); defer { lock.unlock() }
        var status: Int32 = 0
        name.withCString { cName in
            status = aether_reset_control_profile(handle, cName)
        }
        try check(status)
    }

    // MARK: - Settings

    func getSettings() throws -> Settings {
        lock.lock(); defer { lock.unlock() }
        return try jsonCall("aether_get_settings") { aether_get_settings(handle, $0) }
    }

    func saveSettings(_ settings: Settings) throws {
        lock.lock(); defer { lock.unlock() }
        let data = try AetherJSON.encoder.encode(settings)
        let json = String(data: data, encoding: .utf8) ?? "{}"
        var status: Int32 = 0
        json.withCString { cJson in
            status = aether_save_settings(handle, cJson)
        }
        try check(status)
    }
}
