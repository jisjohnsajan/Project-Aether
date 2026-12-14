//
//  Models.swift
//  Aether — Codable mirrors of the Rust core's JSON payloads
//
//  Wire-format notes (REVIEWER: verify spellings against the Rust side):
//  * The Rust core emits snake_case JSON. AetherJSON.decoder applies
//    .convertFromSnakeCase; the encoder applies .convertToSnakeCase.
//  * All decoding is deliberately tolerant (decodeIfPresent + defaults)
//    because the core's payloads evolve; unknown or missing fields must
//    never crash the app — the core is a moving surface.
//  * Game modes travel capitalized on the wire ("Survival"), matching the
//    aether.h create-world example. Control-profile actions/shapes travel
//    lowercase ("jump", "circle"). Decoders accept case-insensitive input
//    and fall back to a safe default for unknown values.
//
//  Source-only deliverable: authored on a headless Linux sandbox; not built
//  here.
//

import Foundation

// MARK: - JSON coding shared by core and views

enum AetherJSON {
    /// Decoder for payloads emitted by the Rust core (snake_case keys).
    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()

    /// Encoder matching the core's expected snake_case keys.
    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.keyEncodingStrategy = .convertToSnakeCase
        return e
    }()
}

// MARK: - Enums with tolerant, case-insensitive decoding

/// `game_mode` on the wire (aether.h: {"name":"My world","game_mode":"Survival"}).
enum GameMode: String, Codable, CaseIterable, Hashable, Sendable {
    case survival = "Survival"
    case creative = "Creative"
    case adventure = "Adventure"
    case hardcore = "Hardcore"
    case spectator = "Spectator"
    case custom = "Custom"

    var displayName: String { rawValue }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = GameMode(rawValue: raw.lowercased().capitalized) ?? .custom
    }
}

/// Graphics quality preset (settings JSON `graphics.preset`).
enum GraphicsPreset: String, Codable, CaseIterable, Hashable, Sendable {
    case low = "Low"
    case balanced = "Balanced"
    case high = "High"
    case ultra = "Ultra"
    case custom = "Custom"

    var displayName: String { rawValue }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = GraphicsPreset(rawValue: raw.lowercased().capitalized) ?? .custom
    }
}

/// Particle density (settings JSON `graphics.particles`).
enum ParticlesSetting: String, Codable, CaseIterable, Hashable, Sendable {
    case all = "All"
    case decreased = "Decreased"
    case minimal = "Minimal"
    case custom = "Custom"

    var displayName: String { rawValue }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = ParticlesSetting(rawValue: raw.lowercased().capitalized) ?? .custom
    }
}

/// Control handedness (settings JSON `input.handedness`).
enum Handedness: String, Codable, CaseIterable, Hashable, Sendable {
    case left = "Left"
    case right = "Right"

    var displayName: String { rawValue }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = Handedness(rawValue: raw.lowercased().capitalized) ?? .right
    }
}

// MARK: Engines

/// One entry of `aether_engine_list`'s JSON array:
/// {"id":0,"name":"Horizon native","version":"...","capabilities":{...}}
struct EngineInfo: Codable, Identifiable, Hashable, Sendable {
    var id: Int32
    var name: String
    var version: String?
    var capabilities: EngineCapabilities?

    init(id: Int32 = 0, name: String = "", version: String? = nil,
         capabilities: EngineCapabilities? = nil) {
        self.id = id
        self.name = name
        self.version = version
        self.capabilities = capabilities
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = (try? c.decodeIfPresent(Int32.self, forKey: .id)) ?? 0
        name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? "engine \(id)"
        version = try? c.decodeIfPresent(String.self, forKey: .version)
        capabilities = try? c.decodeIfPresent(EngineCapabilities.self, forKey: .capabilities)
    }
}

/// Engine capability block — shape evolves with the core; every field optional.
struct EngineCapabilities: Codable, Hashable, Sendable {
    var renderingBackend: RenderingBackend?
    var headless: Bool?
    var maxRenderDistance: Int?
    var supportsSaveStates: Bool?

    init(renderingBackend: RenderingBackend? = nil, headless: Bool? = nil,
         maxRenderDistance: Int? = nil, supportsSaveStates: Bool? = nil) {
        self.renderingBackend = renderingBackend
        self.headless = headless
        self.maxRenderDistance = maxRenderDistance
        self.supportsSaveStates = supportsSaveStates
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        renderingBackend = try? c.decodeIfPresent(RenderingBackend.self, forKey: .renderingBackend)
        headless = try? c.decodeIfPresent(Bool.self, forKey: .headless)
        maxRenderDistance = try? c.decodeIfPresent(Int.self, forKey: .maxRenderDistance)
        supportsSaveStates = try? c.decodeIfPresent(Bool.self, forKey: .supportsSaveStates)
    }
}

/// Rendering backend identity — accepts either a bare string ("Metal") or an
/// object ({"name":"Metal",...}) because the core's shape is still settling.
struct RenderingBackend: Hashable, Sendable {
    var name: String
}

extension RenderingBackend: Codable {
    init(from decoder: Decoder) throws {
        if let bare = try? decoder.singleValueContainer().decode(String.self) {
            name = bare
            return
        }
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? "unknown"
    }

    private enum CodingKeys: String, CodingKey { case name }
}

// MARK: Worlds

/// WorldDescriptor as emitted by the core (snake_case keys are mapped
/// automatically by the decoder).
struct WorldDescriptor: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var gameMode: GameMode
    var seed: Int64?
    var createdUnix: Int64?
    var lastPlayedUnix: Int64?
    var sizeBytes: Int64?
    var source: String?
    var format: String?

    init(id: String = "", name: String = "", gameMode: GameMode = .custom,
         seed: Int64? = nil, createdUnix: Int64? = nil, lastPlayedUnix: Int64? = nil,
         sizeBytes: Int64? = nil, source: String? = nil, format: String? = nil) {
        self.id = id
        self.name = name
        self.gameMode = gameMode
        self.seed = seed
        self.createdUnix = createdUnix
        self.lastPlayedUnix = lastPlayedUnix
        self.sizeBytes = sizeBytes
        self.source = source
        self.format = format
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = (try? c.decodeIfPresent(String.self, forKey: .id)) ?? ""
        name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? id
        gameMode = (try? c.decodeIfPresent(GameMode.self, forKey: .gameMode)) ?? .custom
        seed = try? c.decodeIfPresent(Int64.self, forKey: .seed)
        createdUnix = try? c.decodeIfPresent(Int64.self, forKey: .createdUnix)
        lastPlayedUnix = try? c.decodeIfPresent(Int64.self, forKey: .lastPlayedUnix)
        sizeBytes = try? c.decodeIfPresent(Int64.self, forKey: .sizeBytes)
        source = try? c.decodeIfPresent(String.self, forKey: .source)
        format = try? c.decodeIfPresent(String.self, forKey: .format)
    }
}

/// {"name":"My world","game_mode":"Survival","seed":1234} — seed optional.
struct CreateWorldRequest: Encodable, Sendable {
    var name: String
    var gameMode: GameMode
    var seed: Int64?

    init(name: String, gameMode: GameMode, seed: Int64? = nil) {
        self.name = name
        self.gameMode = gameMode
        self.seed = seed
    }
}

/// aether_session_start payload:
/// {"world_id":"my-world","mode":"Singleplayer","render_distance":8}
/// (documented in aether.h — fields beyond these are not sent).
struct SessionConfig: Encodable, Sendable {
    var worldId: String?
    var mode: String
    var renderDistance: Int

    init(worldId: String?, mode: String = "Singleplayer", renderDistance: Int) {
        self.worldId = worldId
        self.mode = mode
        self.renderDistance = renderDistance
    }
}

// MARK: - Settings

struct Settings: Codable, Equatable, Sendable {
    var graphics: GraphicsSettings
    var audio: AudioSettings
    var input: InputSettings
    var diagnostics: DiagnosticsSettings

    init(graphics: GraphicsSettings = GraphicsSettings(),
         audio: AudioSettings = AudioSettings(),
         input: InputSettings = InputSettings(),
         diagnostics: DiagnosticsSettings = DiagnosticsSettings()) {
        self.graphics = graphics
        self.audio = audio
        self.input = input
        self.diagnostics = diagnostics
    }

    /// Memory-conscious defaults for the iPhone XR class (A12, 3 GB):
    /// frame limiter 60 fps, render distance 8 chunks.
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        graphics = (try? c.decodeIfPresent(GraphicsSettings.self, forKey: .graphics)) ?? GraphicsSettings()
        audio = (try? c.decodeIfPresent(AudioSettings.self, forKey: .audio)) ?? AudioSettings()
        input = (try? c.decodeIfPresent(InputSettings.self, forKey: .input)) ?? InputSettings()
        diagnostics = (try? c.decodeIfPresent(DiagnosticsSettings.self, forKey: .diagnostics)) ?? DiagnosticsSettings()
    }

    static var defaults: Settings { Settings() }
}

struct GraphicsSettings: Codable, Equatable, Sendable {
    var renderDistance: Int
    var resolutionScale: Double
    /// nil == unlimited.
    var fpsLimit: Int?
    var vsync: Bool
    var preset: GraphicsPreset
    var particles: ParticlesSetting

    init(renderDistance: Int = 8,          // XR-class memory-conscious default
         resolutionScale: Double = 1.0,
         fpsLimit: Int? = 60,              // frame limiter default 60
         vsync: Bool = true,
         preset: GraphicsPreset = .balanced,
         particles: ParticlesSetting = .all) {
        self.renderDistance = renderDistance
        self.resolutionScale = resolutionScale
        self.fpsLimit = fpsLimit
        self.vsync = vsync
        self.preset = preset
        self.particles = particles
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        renderDistance = (try? c.decodeIfPresent(Int.self, forKey: .renderDistance)) ?? 8
        resolutionScale = (try? c.decodeIfPresent(Double.self, forKey: .resolutionScale)) ?? 1.0
        let rawFps = try? c.decodeIfPresent(Int.self, forKey: .fpsLimit)
        fpsLimit = rawFps ?? 60             // absent -> keep the 60 fps default
        vsync = (try? c.decodeIfPresent(Bool.self, forKey: .vsync)) ?? true
        preset = (try? c.decodeIfPresent(GraphicsPreset.self, forKey: .preset)) ?? .balanced
        particles = (try? c.decodeIfPresent(ParticlesSetting.self, forKey: .particles)) ?? .all
    }
}

struct AudioSettings: Codable, Equatable, Sendable {
    var masterVolume: Double
    var musicVolume: Double
    var sfxVolume: Double

    init(masterVolume: Double = 1.0, musicVolume: Double = 0.7, sfxVolume: Double = 0.8) {
        self.masterVolume = masterVolume
        self.musicVolume = musicVolume
        self.sfxVolume = sfxVolume
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        masterVolume = (try? c.decodeIfPresent(Double.self, forKey: .masterVolume)) ?? 1.0
        musicVolume = (try? c.decodeIfPresent(Double.self, forKey: .musicVolume)) ?? 0.7
        sfxVolume = (try? c.decodeIfPresent(Double.self, forKey: .sfxVolume)) ?? 0.8
    }
}

struct InputSettings: Codable, Equatable, Sendable {
    /// Camera look sensitivity multiplier.
    var sensitivity: Double
    var invertLookY: Bool
    var handedness: Handedness

    init(sensitivity: Double = 1.0, invertLookY: Bool = false, handedness: Handedness = .right) {
        self.sensitivity = sensitivity
        self.invertLookY = invertLookY
        self.handedness = handedness
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        sensitivity = (try? c.decodeIfPresent(Double.self, forKey: .sensitivity)) ?? 1.0
        invertLookY = (try? c.decodeIfPresent(Bool.self, forKey: .invertLookY)) ?? false
        handedness = (try? c.decodeIfPresent(Handedness.self, forKey: .handedness)) ?? .right
    }
}

struct DiagnosticsSettings: Codable, Equatable, Sendable {
    var shareDiagnostics: Bool
    var includeLogs: Bool

    init(shareDiagnostics: Bool = false, includeLogs: Bool = false) {
        self.shareDiagnostics = shareDiagnostics
        self.includeLogs = includeLogs
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        shareDiagnostics = (try? c.decodeIfPresent(Bool.self, forKey: .shareDiagnostics)) ?? false
        includeLogs = (try? c.decodeIfPresent(Bool.self, forKey: .includeLogs)) ?? false
    }
}

// MARK: - Control profiles

/// Logical action bound to a virtual control. Wire values are lowercase
/// ("jump"); unknown values decode to .unknown and are preserved through
/// the editor as a no-key action.
enum ControlAction: String, Codable, CaseIterable, Hashable, Sendable {
    case jump = "jump"
    case sneak = "sneak"
    case sprint = "sprint"
    case attack = "attack"
    case use = "use"
    case inventory = "inventory"
    case chat = "chat"
    case drop = "drop"
    case pause = "pause"
    case unknown = "unknown"

    var displayName: String {
        switch self {
        case .jump: return "Jump"
        case .sneak: return "Sneak"
        case .sprint: return "Sprint"
        case .attack: return "Attack"
        case .use: return "Use / Place"
        case .inventory: return "Inventory"
        case .chat: return "Chat"
        case .drop: return "Drop"
        case .pause: return "Pause"
        case .unknown: return "Unmapped"
        }
    }

    var symbolName: String {
        switch self {
        case .jump: return "arrow.up"
        case .sneak: return "arrow.down"
        case .sprint: return "hare"
        case .attack: return "hand.tap"
        case .use: return "hand.point.up.left"
        case .inventory: return "square.grid.2x2"
        case .chat: return "bubble.left"
        case .drop: return "arrow.down.right"
        case .pause: return "pause"
        case .unknown: return "questionmark"
        }
    }

    /// Logical key name for aether_send_key (aether.h: "Space", "Escape", …).
    /// Pointer-style actions (attack/use) ride the touch stream instead.
    /// REVIEWER: confirm the engine's logical-key spellings at integration.
    var keycode: String? {
        switch self {
        case .jump: return "Space"
        case .sneak: return "ShiftLeft"
        case .sprint: return "ControlLeft"
        case .inventory: return "KeyE"
        case .chat: return "KeyT"
        case .drop: return "KeyQ"
        case .pause: return "Escape"
        case .attack, .use, .unknown: return nil
        }
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = ControlAction(rawValue: raw.lowercased()) ?? .unknown
    }
}

/// Visual style of a virtual button (wire values "circle" / "square").
enum ControlShape: String, Codable, CaseIterable, Hashable, Sendable {
    case circle = "circle"
    case square = "square"

    var displayName: String {
        switch self {
        case .circle: return "Circle"
        case .square: return "Rounded square"
        }
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self)) ?? ""
        self = ControlShape(rawValue: raw.lowercased()) ?? .circle
    }
}

/// A virtual button. Coordinates are normalized (0.0–1.0, origin top-left,
/// portrait-agnostic logical viewport — the same space aether_send_touch
/// consumes). `size` is a normalized diameter; the UI enforces a 44 pt
/// minimum hit target regardless of visual size.
struct ButtonSpec: Codable, Hashable, Identifiable, Sendable {
    var id: UUID
    var action: ControlAction
    var x: Double
    var y: Double
    var size: Double
    var opacity: Double
    var shape: ControlShape
    var label: String?

    init(id: UUID = UUID(), action: ControlAction, x: Double, y: Double,
         size: Double = 0.10, opacity: Double = 0.85, shape: ControlShape = .circle,
         label: String? = nil) {
        self.id = id
        self.action = action
        self.x = x
        self.y = y
        self.size = size
        self.opacity = opacity
        self.shape = shape
        self.label = label
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = (try? c.decodeIfPresent(UUID.self, forKey: .id)) ?? UUID()
        action = (try? c.decodeIfPresent(ControlAction.self, forKey: .action)) ?? .unknown
        x = (try? c.decodeIfPresent(Double.self, forKey: .x)) ?? 0.5
        y = (try? c.decodeIfPresent(Double.self, forKey: .y)) ?? 0.5
        size = (try? c.decodeIfPresent(Double.self, forKey: .size)) ?? 0.10
        opacity = (try? c.decodeIfPresent(Double.self, forKey: .opacity)) ?? 0.85
        shape = (try? c.decodeIfPresent(ControlShape.self, forKey: .shape)) ?? .circle
        label = try? c.decodeIfPresent(String.self, forKey: .label)
    }
}

/// Virtual joystick placement (same normalized coordinate space).
struct JoystickSpec: Codable, Hashable, Sendable {
    var x: Double
    var y: Double
    var size: Double
    var opacity: Double
    var label: String?

    init(x: Double = 0.20, y: Double = 0.74, size: Double = 0.24,
         opacity: Double = 0.85, label: String? = "Move") {
        self.x = x
        self.y = y
        self.size = size
        self.opacity = opacity
        self.label = label
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        x = (try? c.decodeIfPresent(Double.self, forKey: .x)) ?? 0.20
        y = (try? c.decodeIfPresent(Double.self, forKey: .y)) ?? 0.74
        size = (try? c.decodeIfPresent(Double.self, forKey: .size)) ?? 0.24
        opacity = (try? c.decodeIfPresent(Double.self, forKey: .opacity)) ?? 0.85
        label = try? c.decodeIfPresent(String.self, forKey: .label)
    }
}

/// A full control profile as persisted by the core
/// (aether_save_control_profile / aether_get_control_profile).
struct ControlProfile: Codable, Equatable, Sendable {
    var name: String
    var buttons: [ButtonSpec]
    var joystick: JoystickSpec

    static let defaultName = "default"

    init(name: String = ControlProfile.defaultName,
         buttons: [ButtonSpec] = [],
         joystick: JoystickSpec = JoystickSpec()) {
        self.name = name
        self.buttons = buttons
        self.joystick = joystick
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = (try? c.decodeIfPresent(String.self, forKey: .name)) ?? ControlProfile.defaultName
        buttons = (try? c.decodeIfPresent([ButtonSpec].self, forKey: .buttons)) ?? []
        joystick = (try? c.decodeIfPresent(JoystickSpec.self, forKey: .joystick)) ?? JoystickSpec()
    }

    /// Mirrors every element horizontally (x -> 1 - x). Involution: applying
    /// it twice restores the original layout.
    mutating func mirrorX() {
        joystick.x = 1.0 - joystick.x
        for index in buttons.indices {
            buttons[index].x = 1.0 - buttons[index].x
        }
    }

    /// Sensible touch layout for a right-handed player on a modern iPhone.
    static func defaultProfile() -> ControlProfile {
        ControlProfile(
            name: defaultName,
            buttons: [
                ButtonSpec(action: .jump, x: 0.82, y: 0.66, size: 0.12, opacity: 0.9, label: "JUMP"),
                ButtonSpec(action: .sneak, x: 0.64, y: 0.82, size: 0.10, opacity: 0.75, label: "SNEAK"),
                ButtonSpec(action: .sprint, x: 0.87, y: 0.86, size: 0.09, opacity: 0.75, label: "SPRINT"),
                ButtonSpec(action: .attack, x: 0.70, y: 0.54, size: 0.11, opacity: 0.8, label: "ATK"),
                ButtonSpec(action: .use, x: 0.56, y: 0.66, size: 0.10, opacity: 0.8, label: "USE"),
                ButtonSpec(action: .inventory, x: 0.90, y: 0.12, size: 0.08, opacity: 0.7, label: "INV"),
                ButtonSpec(action: .chat, x: 0.78, y: 0.12, size: 0.08, opacity: 0.7, label: "CHAT")
            ],
            joystick: JoystickSpec(x: 0.20, y: 0.74, size: 0.24, opacity: 0.85, label: "Move")
        )
    }
}

// MARK: - Performance

/// Perf data — decoded from event payload JSON AND built directly from the
/// C struct `aether_perf_snapshot_t` (aether_perf_snapshot()).
struct PerfSnapshot: Codable, Equatable, Sendable {
    var fps: Double
    var frameTimeAvgMs: Double
    var onePercentLowFps: Double
    var frameTimeMaxMs: Double
    var rssKb: UInt64
    var renderDistance: Int
    var thermalState: Int32

    init(fps: Double = 0, frameTimeAvgMs: Double = 0, onePercentLowFps: Double = 0,
         frameTimeMaxMs: Double = 0, rssKb: UInt64 = 0, renderDistance: Int = 0,
         thermalState: Int32 = 0) {
        self.fps = fps
        self.frameTimeAvgMs = frameTimeAvgMs
        self.onePercentLowFps = onePercentLowFps
        self.frameTimeMaxMs = frameTimeMaxMs
        self.rssKb = rssKb
        self.renderDistance = renderDistance
        self.thermalState = thermalState
    }

    /// From the fixed-layout C struct returned by aether_perf_snapshot().
    init(c: aether_perf_snapshot_t) {
        fps = c.fps
        frameTimeAvgMs = c.frame_time_ms_avg
        onePercentLowFps = c.one_percent_low_fps
        frameTimeMaxMs = c.frame_time_ms_max
        rssKb = c.rss_kb
        renderDistance = Int(c.render_distance)
        thermalState = c.thermal_state
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        fps = (try? c.decodeIfPresent(Double.self, forKey: .fps)) ?? 0
        frameTimeAvgMs = (try? c.decodeIfPresent(Double.self, forKey: .frameTimeAvgMs)) ?? 0
        onePercentLowFps = (try? c.decodeIfPresent(Double.self, forKey: .onePercentLowFps)) ?? 0
        frameTimeMaxMs = (try? c.decodeIfPresent(Double.self, forKey: .frameTimeMaxMs)) ?? 0
        rssKb = (try? c.decodeIfPresent(UInt64.self, forKey: .rssKb)) ?? 0
        renderDistance = (try? c.decodeIfPresent(Int.self, forKey: .renderDistance)) ?? 0
        thermalState = (try? c.decodeIfPresent(Int32.self, forKey: .thermalState)) ?? 0
    }

    static let zero = PerfSnapshot()

    var rssMB: Double { Double(rssKb) / 1024.0 }

    /// thermal_state: 0 unknown, 1 nominal, 2 fair, 3 serious, 4 critical.
    var thermalLabel: String {
        switch thermalState {
        case 1: return "Nominal"
        case 2: return "Fair"
        case 3: return "Serious"
        case 4: return "Critical"
        default: return "Unknown"
        }
    }
}

// MARK: - Doctor

/// Environment/storage/engine report. The raw JSON is kept verbatim (shown
/// in AboutView); the typed fields are best-effort and optional because the
/// doctor payload evolves fastest of all.
struct DoctorReport: Sendable {
    let rawJSON: String
    let coreVersion: String?
    let abiVersion: Int?
    let storage: DoctorStorageInfo?
    let engines: [EngineInfo]?
    let warnings: [String]?

    static let empty = DoctorReport(rawJSON: "{}", coreVersion: nil, abiVersion: nil,
                                    storage: nil, engines: nil, warnings: nil)

    static func parse(_ rawJSON: String) -> DoctorReport {
        guard let data = rawJSON.data(using: .utf8),
              let dto = try? AetherJSON.decoder.decode(DoctorDTO.self, from: data) else {
            return empty
        }
        return DoctorReport(
            rawJSON: rawJSON,
            coreVersion: dto.coreVersion,
            abiVersion: dto.abiVersion,
            storage: dto.storage.map { DoctorStorageInfo(freeBytes: $0.freeBytes, totalBytes: $0.totalBytes) },
            engines: dto.engines,
            warnings: dto.warnings
        )
    }
}

struct DoctorStorageInfo: Sendable {
    var freeBytes: Int64?
    var totalBytes: Int64?
}

/// Strictly-tolerant private mirror of the doctor JSON.
private struct DoctorDTO: Decodable {
    var coreVersion: String?
    var abiVersion: Int?
    var storage: DoctorStorageDTO?
    var engines: [EngineInfo]?
    var warnings: [String]?

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        coreVersion = try? c.decodeIfPresent(String.self, forKey: .coreVersion)
        abiVersion = try? c.decodeIfPresent(Int.self, forKey: .abiVersion)
        storage = try? c.decodeIfPresent(DoctorStorageDTO.self, forKey: .storage)
        engines = try? c.decodeIfPresent([EngineInfo].self, forKey: .engines)
        warnings = try? c.decodeIfPresent([String].self, forKey: .warnings)
    }

    enum CodingKeys: String, CodingKey {
        case coreVersion, abiVersion, storage, engines, warnings
    }
}

private struct DoctorStorageDTO: Decodable {
    var freeBytes: Int64?
    var totalBytes: Int64?

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        freeBytes = try? c.decodeIfPresent(Int64.self, forKey: .freeBytes)
        totalBytes = try? c.decodeIfPresent(Int64.self, forKey: .totalBytes)
    }

    enum CodingKeys: String, CodingKey { case freeBytes, totalBytes }
}

// MARK: - Events

/// aether_event_kind values (mirror of aether.h).
enum AetherEventKind: Int32, CaseIterable, Sendable {
    case log = 0        // {"level":"info","message":"..."}
    case state = 1      // {"status":"Running"}
    case frame = 2      // perf snapshot JSON
    case worldSaved = 3 // {"world_id":"..."}
    case error = 4      // {"message":"..."}
    case exit = 5       // {"reason":"..."}
}

enum AetherEventPayload: Equatable, Sendable {
    case log(level: String, message: String)
    case state(status: String)
    case frame(PerfSnapshot)
    case worldSaved(worldId: String)
    case error(message: String)
    case exit(reason: String)
    /// Payload we could not interpret — surfaced verbatim in the log.
    case raw(String)
}

/// Envelope for one engine event (callback or drained poll event).
struct AetherEvent: Sendable {
    let kind: AetherEventKind
    let payload: AetherEventPayload
    let rawJSON: String?

    static func parse(kind rawKind: Int32, rawJSON: String?) -> AetherEvent {
        let rawText = rawJSON ?? ""
        guard let kind = AetherEventKind(rawValue: rawKind) else {
            // Unknown event kind: keep the text, label it as a log line.
            return AetherEvent(kind: .log, payload: .raw(rawText), rawJSON: rawJSON)
        }
        guard let data = rawJSON?.data(using: .utf8) else {
            return AetherEvent(kind: kind, payload: .raw(rawText), rawJSON: rawJSON)
        }
        switch kind {
        case .log:
            let dto = try? AetherJSON.decoder.decode(LogDTO.self, from: data)
            return AetherEvent(kind: kind,
                               payload: .log(level: dto?.level ?? "info", message: dto?.message ?? rawText),
                               rawJSON: rawJSON)
        case .state:
            let dto = try? AetherJSON.decoder.decode(StateDTO.self, from: data)
            return AetherEvent(kind: kind,
                               payload: .state(status: dto?.status ?? rawText),
                               rawJSON: rawJSON)
        case .frame:
            if let snap = try? AetherJSON.decoder.decode(PerfSnapshot.self, from: data) {
                return AetherEvent(kind: kind, payload: .frame(snap), rawJSON: rawJSON)
            }
            return AetherEvent(kind: kind, payload: .raw(rawText), rawJSON: rawJSON)
        case .worldSaved:
            let dto = try? AetherJSON.decoder.decode(WorldSavedDTO.self, from: data)
            return AetherEvent(kind: kind,
                               payload: .worldSaved(worldId: dto?.worldId ?? rawText),
                               rawJSON: rawJSON)
        case .error:
            let dto = try? AetherJSON.decoder.decode(ErrorDTO.self, from: data)
            return AetherEvent(kind: kind,
                               payload: .error(message: dto?.message ?? rawText),
                               rawJSON: rawJSON)
        case .exit:
            let dto = try? AetherJSON.decoder.decode(ExitDTO.self, from: data)
            return AetherEvent(kind: kind,
                               payload: .exit(reason: dto?.reason ?? rawText),
                               rawJSON: rawJSON)
        }
    }

    /// Parses one JSON string drained from aether_poll_event. The poll
    /// channel may carry either a {"kind": N, ...} envelope or the bare
    /// payload; unknown shapes land in `.raw`.
    static func parsePoll(json: String) -> AetherEvent {
        if let data = json.data(using: .utf8),
           let envelope = try? AetherJSON.decoder.decode(PollEnvelopeDTO.self, from: data),
           let kind = envelope.kind {
            return parse(kind: kind, rawJSON: json)
        }
        if let data = json.data(using: .utf8) {
            // Strict DTOs (non-optional fields) so a missing key means "not this shape".
            if let state = try? AetherJSON.decoder.decode(StateDTO.self, from: data), state.status != nil {
                return AetherEvent(kind: .state, payload: .state(status: state.status!), rawJSON: json)
            }
            if let log = try? AetherJSON.decoder.decode(LogDTO.self, from: data), log.message != nil {
                return AetherEvent(kind: .log, payload: .log(level: log.level ?? "info", message: log.message!), rawJSON: json)
            }
            if let frame = try? AetherJSON.decoder.decode(StrictFrameDTO.self, from: data) {
                let snap = try? AetherJSON.decoder.decode(PerfSnapshot.self, from: data)
                return AetherEvent(kind: .frame, payload: .frame(snap ?? .zero), rawJSON: json)
            }
            if let world = try? AetherJSON.decoder.decode(WorldSavedDTO.self, from: data), world.worldId != nil {
                return AetherEvent(kind: .worldSaved, payload: .worldSaved(worldId: world.worldId!), rawJSON: json)
            }
            if let exit = try? AetherJSON.decoder.decode(ExitDTO.self, from: data), exit.reason != nil {
                return AetherEvent(kind: .exit, payload: .exit(reason: exit.reason!), rawJSON: json)
            }
        }
        return AetherEvent(kind: .log, payload: .raw(json), rawJSON: json)
    }
}

// Tolerant payload DTOs (optional fields decode to defaults).
private struct LogDTO: Decodable {
    var level: String?
    var message: String?
}
private struct StateDTO: Decodable {
    var status: String?
}
private struct WorldSavedDTO: Decodable {
    var worldId: String?
}
private struct ErrorDTO: Decodable {
    var message: String?
}
private struct ExitDTO: Decodable {
    var reason: String?
}
private struct PollEnvelopeDTO: Decodable {
    var kind: Int32?
}
/// Strict fps carrier so poll heuristics can reject non-frame payloads.
private struct StrictFrameDTO: Decodable {
    var fps: Double
}
