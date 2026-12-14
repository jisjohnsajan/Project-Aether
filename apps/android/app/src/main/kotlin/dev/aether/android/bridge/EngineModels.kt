@file:Suppress("unused")

package dev.aether.android.bridge

import kotlinx.serialization.json.Json
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Kotlin models for every JSON payload crossing the FFI boundary (see
 * platform/include/aether.h: "All rich data crosses the boundary as UTF-8 JSON
 * payloads").
 *
 * Wire conventions:
 *  - field names are snake_case (Rust serde defaults), hence @SerialName;
 *  - enum variants are PascalCase and must match the Rust enum variant names
 *    exactly (e.g. "Survival", "Balanced", "Right");
 *  - every field that the core may omit carries a default, so decoding stays
 *    tolerant to additive changes on the core side.
 */

/** Shared decoder — tolerant of unknown keys and null-vs-default drift. */
val AetherJson: Json = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    encodeDefaults = true
}

// ============================================================================
// Engines
// ============================================================================

@Serializable
data class EngineInfo(
    @SerialName("id") val id: Int,
    @SerialName("name") val name: String,
    @SerialName("version") val version: String = "",
    @SerialName("capabilities") val capabilities: EngineCapabilities = EngineCapabilities(),
)

/** Wire matches aether_api::EngineCapabilities exactly. */
@Serializable
data class EngineCapabilities(
    @SerialName("rendering_backends") val renderingBackends: List<RenderingBackend> = emptyList(),
    @SerialName("max_render_distance") val maxRenderDistance: Int = 32,
    @SerialName("supports_simulation_distance") val supportsSimulationDistance: Boolean = false,
    @SerialName("supports_resource_packs") val supportsResourcePacks: Boolean = false,
    @SerialName("supports_native_mods") val supportsNativeMods: Boolean = false,
    @SerialName("supports_java_mods") val supportsJavaMods: Boolean = false,
    @SerialName("supports_offline_singleplayer") val supportsOfflineSingleplayer: Boolean = true,
    @SerialName("min_memory_mb") val minMemoryMb: Int = 0,
)

@Serializable
enum class RenderingBackend { Vulkan, GlEs3, Metal }

// ============================================================================
// Worlds
// ============================================================================

@Serializable
enum class GameMode { Survival, Creative, Hardcore, Spectator }

@Serializable
enum class WorldSource { Created, Imported }

@Serializable
data class WorldDescriptor(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    @SerialName("game_mode") val gameMode: GameMode = GameMode.Survival,
    @SerialName("seed") val seed: Long? = null,
    @SerialName("created_unix") val createdUnix: Long? = null, // epoch seconds
    @SerialName("last_played_unix") val lastPlayedUnix: Long? = null, // epoch seconds
    @SerialName("size_bytes") val sizeBytes: Long? = null,
    @SerialName("source") val source: WorldSource = WorldSource.Created,
    @SerialName("format") val format: String = "java-vanilla",
)

/** aether_create_world request: {"name":..,"game_mode":..,"seed":optional} */
@Serializable
data class CreateWorldRequest(
    @SerialName("name") val name: String,
    @SerialName("game_mode") val gameMode: GameMode,
    @SerialName("seed") val seed: Long? = null,
)

/** aether_session_start request:
 *  {"world_id":"my-world","mode":"Singleplayer","render_distance":8} */
@Serializable
data class SessionStartRequest(
    @SerialName("world_id") val worldId: String,
    @SerialName("mode") val mode: String = "Singleplayer",
    @SerialName("render_distance") val renderDistance: Int? = null,
)

// ============================================================================
// Settings (aether_get_settings / aether_save_settings payload)
// ============================================================================

@Serializable
data class AetherSettings(
    @SerialName("settings_version") val settingsVersion: Int = 1,
    @SerialName("graphics") val graphics: GraphicsSettings = GraphicsSettings(),
    @SerialName("audio") val audio: AudioSettings = AudioSettings(),
    @SerialName("input") val input: InputSettings = InputSettings(),
    @SerialName("storage") val storage: StorageSettings = StorageSettings(),
    @SerialName("diagnostics") val diagnostics: DiagnosticsSettings = DiagnosticsSettings(),
)

@Serializable
data class GraphicsSettings(
    /** 2..32 chunks; null = engine default. */
    @SerialName("render_distance") val renderDistance: Int? = null,
    @SerialName("simulation_distance") val simulationDistance: Int? = null,
    /** 0.5..1.0; null = engine default (1.0). */
    @SerialName("resolution_scale") val resolutionScale: Double? = null,
    /** null = unlimited. */
    @SerialName("fps_limit") val fpsLimit: Int? = null,
    @SerialName("graphics_preset") val graphicsPreset: GraphicsPreset = GraphicsPreset.Balanced,
    @SerialName("vsync") val vsync: Boolean = true,
    @SerialName("particles") val particles: ParticlesMode = ParticlesMode.All,
    /** 0.5..2.0 multiplier; null = engine default. */
    @SerialName("entity_distance") val entityDistance: Double? = null,
)

@Serializable
enum class GraphicsPreset { Performance, Balanced, Fancy }

@Serializable
enum class ParticlesMode { All, Decreased, Minimal }

@Serializable
data class AudioSettings(
    /** 0.0..1.0 each; null = engine default. */
    @SerialName("master") val master: Double? = null,
    @SerialName("music") val music: Double? = null,
    @SerialName("sfx") val sfx: Double? = null,
)

@Serializable
data class InputSettings(
    /** 0.1..2.0 look sensitivity multiplier. */
    @SerialName("sensitivity") val sensitivity: Double = 1.0,
    @SerialName("invert_y") val invertY: Boolean = false,
    @SerialName("left_handed") val leftHanded: Boolean = false,
    @SerialName("prefer_dpad") val preferDpad: Boolean = false,
)

@Serializable
enum class Handedness { Right, Left }

@Serializable
data class StorageSettings(
    /** Backups kept per world before the core rotates the oldest out. */
    @SerialName("backups_per_world") val backupsPerWorld: Int = 5,
)

@Serializable
data class DiagnosticsSettings(
    @SerialName("performance_overlay") val performanceOverlay: Boolean = false,
)

// ============================================================================
// Control profiles (aether_list/get/save/reset_control_profile payloads)
// ============================================================================

/**
 * Coordinates are screen-normalized (0..1, origin top-left) exactly like
 * [AetherBridge.aether_send_touch] — the same space the core hit-tests in.
 */
@Serializable
data class ControlProfile(
    @SerialName("name") val name: String,
    @SerialName("handedness") val handedness: Handedness = Handedness.Right,
    @SerialName("sensitivity") val sensitivity: Double = 1.0,
    @SerialName("joystick") val joystick: JoystickSpec? = null,
    @SerialName("buttons") val buttons: List<ButtonSpec> = emptyList(),
    @SerialName("layout_version") val layoutVersion: Int = 1,
)

/** x/y: normalized center; size: normalized width fraction; opacity 0..1;
 * mode: "Stick" or "Dpad" (Rust MoveMode wire). */
@Serializable
data class JoystickSpec(
    @SerialName("x") val x: Double,
    @SerialName("y") val y: Double,
    @SerialName("size") val size: Double,
    @SerialName("opacity") val opacity: Double = 0.55,
    @SerialName("mode") val mode: String = "Stick",
)

/** size: normalized width fraction; opacity 0..1; label is the on-screen
 * caption (Rust sends it only when set). */
@Serializable
data class ButtonSpec(
    @SerialName("action") val action: String,
    @SerialName("x") val x: Double,
    @SerialName("y") val y: Double,
    @SerialName("size") val size: Double,
    @SerialName("opacity") val opacity: Double = 0.85,
    @SerialName("shape") val shape: ButtonShape = ButtonShape.Circle,
    @SerialName("label") val label: String? = null,
)

@Serializable
enum class ButtonShape { Circle, Rect }

/** Mirrors the layout for the opposite hand — flips every x coordinate. */
fun ControlProfile.mirrored(): ControlProfile = copy(
    handedness = if (handedness == Handedness.Right) Handedness.Left else Handedness.Right,
    joystick = joystick?.let { it.copy(x = 1.0 - it.x) },
    buttons = buttons.map { it.copy(x = 1.0 - it.x) },
)

// ============================================================================
// Profile validation (required-actions coverage + coordinate sanity)
// ============================================================================

enum class ProfileIssueKind { MissingAction, OutOfRange }

data class ProfileIssue(val kind: ProfileIssueKind, val detail: String)

object ControlProfileDefaults {
    const val DEFAULT_PROFILE_NAME = "default"

    /** Actions every playable profile must expose (joystick covers "Move").
     * Matches aether-controls' REQUIRED_ACTIONS exactly. */
    val REQUIRED_ACTIONS: List<String> =
        listOf("Jump", "Sneak", "Sprint", "Attack", "Interact", "Inventory", "Chat", "Pause")

    /** Full action vocabulary offered by the editor's reassign dialog
     * (PascalCase = aether_api::PlayerAction variant names). */
    val AVAILABLE_ACTIONS: List<String> = REQUIRED_ACTIONS

    /**
     * Fallback layout used when the core has no stored profile yet (e.g. a
     * build without the native core): right-handed, joystick bottom-left.
     */
    fun defaultProfile(): ControlProfile = ControlProfile(
        name = DEFAULT_PROFILE_NAME,
        handedness = Handedness.Right,
        sensitivity = 1.0,
        joystick = JoystickSpec(x = 0.20, y = 0.66, size = 0.16, opacity = 0.55, mode = "Stick"),
        buttons = listOf(
            ButtonSpec("Jump", 0.86, 0.58, 0.11, 0.85, ButtonShape.Circle, "Jump"),
            ButtonSpec("Interact", 0.74, 0.62, 0.10, 0.80, ButtonShape.Circle, "Use"),
            ButtonSpec("Attack", 0.88, 0.78, 0.11, 0.85, ButtonShape.Circle, "Atk"),
            ButtonSpec("Sneak", 0.70, 0.78, 0.10, 0.70, ButtonShape.Circle, "Sneak"),
            ButtonSpec("Inventory", 0.60, 0.88, 0.09, 0.70, ButtonShape.Rect, "Inv"),
            ButtonSpec("Pause", 0.94, 0.50, 0.08, 0.60, ButtonShape.Rect, "Menu"),
        ),
        layoutVersion = 1,
    )
}

/** Required-actions + coordinate-range validation surfaced in the editor UI. */
fun ControlProfile.validate(): List<ProfileIssue> {
    val issues = mutableListOf<ProfileIssue>()
    if (joystick == null) {
        issues += ProfileIssue(ProfileIssueKind.MissingAction, "move")
    }
    joystick?.let { j ->
        if (j.x !in 0.0..1.0 || j.y !in 0.0..1.0 || j.size !in 0.01..0.5) {
            issues += ProfileIssue(ProfileIssueKind.OutOfRange, "joystick")
        }
    }
    val covered = buttons.map { it.action }.toSet()
    ControlProfileDefaults.REQUIRED_ACTIONS.forEach { required ->
        if (required !in covered) {
            issues += ProfileIssue(ProfileIssueKind.MissingAction, required)
        }
    }
    buttons.forEach { b ->
        if (b.x !in 0.0..1.0 || b.y !in 0.0..1.0 || b.size !in 0.02..0.4 || b.opacity !in 0.05..1.0) {
            issues += ProfileIssue(ProfileIssueKind.OutOfRange, b.action)
        }
    }
    return issues
}

// ============================================================================
// Performance (aether_perf_snapshot_json payload)
// ============================================================================

@Serializable
data class PerfSnapshot(
    @SerialName("fps") val fps: Double = 0.0,
    @SerialName("frame_time_ms_avg") val frameTimeMsAvg: Double = 0.0,
    @SerialName("one_percent_low_fps") val onePercentLowFps: Double = 0.0,
    @SerialName("frame_time_ms_max") val frameTimeMsMax: Double = 0.0,
    @SerialName("rss_kb") val rssKb: Long = 0,
    @SerialName("render_distance") val renderDistance: Int = 0,
    @SerialName("thermal_state") val thermalState: Int = 0,
)

/** thermal_state: 0 unknown 1 nominal 2 fair 3 serious 4 critical. */
enum class ThermalState(val value: Int) {
    Unknown(0), Nominal(1), Fair(2), Serious(3), Critical(4);

    companion object {
        fun fromInt(value: Int): ThermalState =
            entries.firstOrNull { it.value == value } ?: Unknown
    }
}

// ============================================================================
// Doctor (aether_doctor payload)
// ============================================================================

@Serializable
data class DoctorReport(
    @SerialName("version") val version: String? = null,
    @SerialName("abi_version") val abiVersion: Int? = null,
    @SerialName("os") val os: String? = null,
    @SerialName("arch") val arch: String? = null,
    @SerialName("memory") val memory: MemoryInfo? = null,
    @SerialName("storage") val storage: StorageInfo? = null,
    @SerialName("settings_valid") val settingsValid: Boolean? = null,
    @SerialName("worlds_count") val worldsCount: Int? = null,
    @SerialName("engines") val engines: List<EngineInfo> = emptyList(),
    @SerialName("native_engine_bundled") val nativeEngineBundled: Boolean? = null,
)

@Serializable
data class MemoryInfo(
    @SerialName("total_kb") val totalKb: Long? = null,
    @SerialName("available_kb") val availableKb: Long? = null,
)

@Serializable
data class StorageInfo(
    @SerialName("root") val root: String? = null,
    @SerialName("used_bytes") val usedBytes: Long? = null,
)

// ============================================================================
// Event envelopes (aether_poll_event payload)
// ============================================================================

/**
 * Envelope: {"kind":"log","payload":{...}} — kind arrives as a string name;
 * numeric kind values from the C enum are normalized too, so both wire forms
 * work. Unknown kinds are preserved as "unknown" for forward-compat.
 */
@Serializable
data class EventEnvelope(
    @SerialName("kind") val kind: String,
    @SerialName("payload") val payload: JsonElement? = null,
) {
    companion object {
        const val KIND_LOG = "log"
        const val KIND_STATE = "state"
        const val KIND_FRAME = "frame"
        const val KIND_WORLD_SAVED = "world_saved"
        const val KIND_ERROR = "error"
        const val KIND_EXIT = "exit"
        const val KIND_UNKNOWN = "unknown"
    }
}

@Serializable
data class LogEventPayload(
    @SerialName("level") val level: String = "info",
    @SerialName("message") val message: String = "",
)

@Serializable
data class StateEventPayload(@SerialName("status") val status: String = "")

@Serializable
data class ErrorEventPayload(@SerialName("message") val message: String = "")

@Serializable
data class ExitEventPayload(@SerialName("reason") val reason: String = "")

@Serializable
data class WorldSavedEventPayload(@SerialName("world_id") val worldId: String = "")

// ============================================================================
// Parse helpers — null-tolerant so a malformed payload never crashes the UI.
// ============================================================================

internal fun parseEngines(json: String): List<EngineInfo>? =
    runCatching { AetherJson.decodeFromString<List<EngineInfo>>(json) }.getOrNull()

internal fun parseWorlds(json: String): List<WorldDescriptor>? =
    runCatching { AetherJson.decodeFromString<List<WorldDescriptor>>(json) }.getOrNull()

internal fun parseWorld(json: String): WorldDescriptor? =
    runCatching { AetherJson.decodeFromString<WorldDescriptor>(json) }.getOrNull()

internal fun parseSettings(json: String): AetherSettings? =
    runCatching { AetherJson.decodeFromString<AetherSettings>(json) }.getOrNull()

internal fun parseDoctor(json: String): DoctorReport? =
    runCatching { AetherJson.decodeFromString<DoctorReport>(json) }.getOrNull()

internal fun parseProfile(json: String): ControlProfile? =
    runCatching { AetherJson.decodeFromString<ControlProfile>(json) }.getOrNull()

internal fun parseProfiles(json: String): List<String>? =
    runCatching { AetherJson.decodeFromString<List<String>>(json) }.getOrNull()

internal fun parsePerfSnapshot(json: String): PerfSnapshot? =
    runCatching { AetherJson.decodeFromString<PerfSnapshot>(json) }.getOrNull()

internal fun parseEventEnvelope(raw: String): EventEnvelope? {
    val obj = runCatching { AetherJson.parseToJsonElement(raw).jsonObject }.getOrNull() ?: return null
    val kindElement = (obj as? JsonObject)?.get("kind") ?: return null
    val kind = runCatching { kindElement.jsonPrimitive.content }.getOrNull() ?: return null
    return EventEnvelope(normalizeEventKind(kind), obj["payload"])
}

private fun normalizeEventKind(kind: String): String {
    val compact = kind.replace("_", "").replace("-", "").lowercase()
    return when (compact) {
        "0", "log" -> EventEnvelope.KIND_LOG
        "1", "state" -> EventEnvelope.KIND_STATE
        "2", "frame" -> EventEnvelope.KIND_FRAME
        "3", "worldsaved" -> EventEnvelope.KIND_WORLD_SAVED
        "4", "error" -> EventEnvelope.KIND_ERROR
        "5", "exit" -> EventEnvelope.KIND_EXIT
        else -> EventEnvelope.KIND_UNKNOWN
    }
}

internal inline fun <reified T> parsePayload(element: JsonElement?): T? =
    element?.let { el ->
        runCatching { AetherJson.decodeFromJsonElement<T>(el) }.getOrNull()
    }

/** Serializes any model with the shared tolerant configuration. */
internal inline fun <reified T> encodeAether(value: T): String = AetherJson.encodeToString(value)
