package dev.aether.android.bridge

import android.content.Context
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import java.io.File

/**
 * Singleton repository that owns the Aether core handle and every FFI call.
 *
 * Threading model:
 *  - created at app start ([initialize]); the core handle lives for the
 *    process lifetime (root = context.filesDir/aether);
 *  - all FFI work runs on a [SupervisorJob] scope pinned to
 *    [Dispatchers.Default] — never the main thread;
 *  - engine events are POLLED (no C callbacks across the JNI boundary):
 *    [pollLoop] drains one [AetherBridge.pollEvent] every ~250 ms while a
 *    session is active; AETHER_ERR_UNAVAILABLE simply means "queue empty";
 *  - [perfTicker] samples [AetherBridge.perfSnapshotJson] every ~500 ms while
 *    a session is Running.
 *
 * UI contract: [state] is a [StateFlow] of an immutable [AppState]; screens
 * collect it and call the suspend API functions. No FFI error ever throws —
 * everything surfaces as [AetherBridge.AetherResult.Err] or as [AppState].
 */
object AetherRepository {

    private const val TAG = "AetherRepository"
    private const val EVENT_POLL_INTERVAL_MS = 250L
    private const val PERF_POLL_INTERVAL_MS = 500L
    private const val MAX_LOG_LINES = 64

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private val _state = MutableStateFlow(AppState())
    val state: StateFlow<AppState> = _state

    /** Opaque int64_t app handle from aether_app_create; 0 = not created. */
    @Volatile
    private var appHandle: Long = 0L

    private var pollJob: Job? = null
    private var perfJob: Job? = null
    private var inputErrorCount = 0L

    @Volatile
    private var bootstrapped = false

    /** Context for asset access during bootstrap (set in [initialize]). */
    private var appContext: Context? = null

    // ------------------------------------------------------------------
    // App lifecycle
    // ------------------------------------------------------------------

    /** Idempotent; called from AetherApplication.onCreate(). */
    fun initialize(context: Context) {
        if (bootstrapped) return
        bootstrapped = true
        appContext = context.applicationContext
        val root = File(context.filesDir, "aether")
        scope.launch { bootstrap(root) }
    }

    private suspend fun bootstrap(root: File) {
        // 1. Native library present? (debug APKs may ship without jniLibs.)
        if (!AetherBridge.libraryLoaded) {
            _state.update {
                it.copy(
                    nativeAvailable = false,
                    initError = "libaether_ffi.so failed to load: " +
                        (AetherBridge.libraryLoadError ?: "unknown load error"),
                )
            }
            return
        }
        // 1b. Ensure the bundled mobile OpenJDK is extracted for this ABI
        // (M2 session 4): the Java engine discovers the runtime under
        // root/runtimes/<abi>/ when a session starts.
        appContext?.let { ctx ->
            JreInstaller.ensureJre(ctx, root)
                .onFailure { t ->
                    _state.update {
                        it.copy(initError = "JRE extraction failed: ${t.message}")
                    }
                }
        }
        // 2. Create the core handle (core creates its directory tree itself).
        //    NOTE: this runs AFTER JRE extraction above — first-launch JRE
        //    extraction (a 38 MB tar.xz -> ~200 MB tree) can take tens of
        //    seconds; during that window coreReady is false and the session
        //    screen must say "still initializing", NOT "not bundled".
        val handle = AetherBridge.appCreate(root.absolutePath)
        if (handle == 0L) {
            _state.update {
                it.copy(
                    nativeAvailable = true,
                    initError = "aether_app_create failed — " +
                        (AetherBridge.lastError().valueOrNull()
                            ?: "see aether_last_error"),
                )
            }
            return
        }
        appHandle = handle

        // 3. Prime every cache.
        _state.update { it.copy(coreReady = true, coreVersion = readVersion(handle)) }
        Log.i(TAG, "aether core ready: ${_state.value.coreVersion}")
        refreshDoctor()
        refreshEngines()
        refreshSettings()
        refreshWorlds()
        refreshControlProfiles()
    }

    private fun readVersion(handle: Long): String? =
        when (val r = AetherBridge.version()) {
            is AetherBridge.AetherResult.Success -> r.value
            is AetherBridge.AetherResult.Err -> {
                Log.w(TAG, "aether_version: ${r.status} ${r.message}")
                null
            }
        }

    // ------------------------------------------------------------------
    // Refreshers (all safe to call from screens via LaunchedEffect)
    // ------------------------------------------------------------------

    suspend fun refreshDoctor() = withContext(Dispatchers.Default) {
        if (appHandle == 0L) return@withContext
        when (val r = AetherBridge.doctor(appHandle)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                it.copy(doctorJson = r.value, doctor = parseDoctor(r.value) ?: it.doctor)
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "doctor: ${r.status} ${r.message}")
        }
    }

    suspend fun refreshEngines() = withContext(Dispatchers.Default) {
        if (appHandle == 0L) return@withContext
        when (val r = AetherBridge.engineList(appHandle)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                it.copy(engines = parseEngines(r.value) ?: it.engines)
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "engineList: ${r.status} ${r.message}")
        }
    }

    suspend fun refreshWorlds() = withContext(Dispatchers.Default) {
        if (appHandle == 0L) return@withContext
        when (val r = AetherBridge.listWorlds(appHandle)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                it.copy(worlds = parseWorlds(r.value) ?: it.worlds)
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "listWorlds: ${r.status} ${r.message}")
        }
    }

    suspend fun refreshSettings() = withContext(Dispatchers.Default) {
        if (appHandle == 0L) return@withContext
        when (val r = AetherBridge.getSettings(appHandle)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                it.copy(settings = parseSettings(r.value) ?: it.settings)
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "getSettings: ${r.status} ${r.message}")
        }
    }

    /**
     * Loads the profile list and the active profile ("default", else the first
     * listed name, else the built-in fallback layout so the editor still works
     * on builds without a persisted profile).
     */
    suspend fun refreshControlProfiles() = withContext(Dispatchers.Default) {
        if (appHandle == 0L) return@withContext
        val names: List<String> = when (val r = AetherBridge.listControlProfiles(appHandle)) {
            is AetherBridge.AetherResult.Success -> parseProfiles(r.value) ?: emptyList()
            is AetherBridge.AetherResult.Err -> {
                Log.w(TAG, "listControlProfiles: ${r.status} ${r.message}")
                emptyList()
            }
        }
        val chosen = ControlProfileDefaults.DEFAULT_PROFILE_NAME
            .let { if (names.contains(it)) it else names.firstOrNull() }
        val profile: ControlProfile? = chosen?.let { name ->
            when (val r = AetherBridge.getControlProfile(appHandle, name)) {
                is AetherBridge.AetherResult.Success -> parseProfile(r.value)
                is AetherBridge.AetherResult.Err -> {
                    Log.w(TAG, "getControlProfile($name): ${r.status} ${r.message}")
                    null
                }
            }
        }
        _state.update {
            it.copy(
                profiles = names,
                activeProfile = profile ?: it.activeProfile ?: ControlProfileDefaults.defaultProfile(),
            )
        }
    }

    // ------------------------------------------------------------------
    // Worlds
    // ------------------------------------------------------------------

    suspend fun createWorld(
        name: String,
        gameMode: GameMode,
        seed: Long?,
    ): AetherBridge.AetherResult<WorldDescriptor> = withContext(Dispatchers.Default) {
        if (appHandle == 0L) {
            return@withContext AetherBridge.AetherResult.Err(
                AetherBridge.AETHER_ERR_UNAVAILABLE,
                "core not available in this build",
            )
        }
        val request = CreateWorldRequest(name = name, gameMode = gameMode, seed = seed)
        when (val r = AetherBridge.createWorld(appHandle, encodeAether(request))) {
            is AetherBridge.AetherResult.Success -> {
                val world = parseWorld(r.value)
                if (world == null) {
                    AetherBridge.AetherResult.Err(
                        AetherBridge.AETHER_ERR_GENERIC,
                        "core returned a malformed WorldDescriptor",
                    )
                } else {
                    refreshWorlds()
                    AetherBridge.AetherResult.Success(world)
                }
            }
            is AetherBridge.AetherResult.Err -> r
        }
    }

    suspend fun deleteWorld(worldId: String): AetherBridge.AetherResult<Unit> =
        withContext(Dispatchers.Default) {
            if (appHandle == 0L) {
                return@withContext AetherBridge.AetherResult.Err(
                    AetherBridge.AETHER_ERR_UNAVAILABLE,
                    "core not available in this build",
                )
            }
            val result = AetherBridge.deleteWorld(appHandle, worldId)
            refreshWorlds()
            result
        }

    suspend fun backupWorld(worldId: String): AetherBridge.AetherResult<Unit> =
        withContext(Dispatchers.Default) {
            if (appHandle == 0L) {
                return@withContext AetherBridge.AetherResult.Err(
                    AetherBridge.AETHER_ERR_UNAVAILABLE,
                    "core not available in this build",
                )
            }
            val result = AetherBridge.backupWorld(appHandle, worldId)
            refreshWorlds()
            result
        }

    // ------------------------------------------------------------------
    // Settings
    // ------------------------------------------------------------------

    suspend fun saveSettings(settings: AetherSettings): AetherBridge.AetherResult<Unit> =
        withContext(Dispatchers.Default) {
            if (appHandle == 0L) {
                return@withContext AetherBridge.AetherResult.Err(
                    AetherBridge.AETHER_ERR_UNAVAILABLE,
                    "core not available in this build",
                )
            }
            when (val r = AetherBridge.saveSettings(appHandle, encodeAether(settings))) {
                is AetherBridge.AetherResult.Success -> {
                    _state.update { it.copy(settings = settings) }
                    AetherBridge.AetherResult.Success(Unit)
                }
                is AetherBridge.AetherResult.Err -> r
            }
        }

    // ------------------------------------------------------------------
    // Control profiles
    // ------------------------------------------------------------------

    suspend fun saveControlProfile(profile: ControlProfile): AetherBridge.AetherResult<Unit> =
        withContext(Dispatchers.Default) {
            if (appHandle == 0L) {
                return@withContext AetherBridge.AetherResult.Err(
                    AetherBridge.AETHER_ERR_UNAVAILABLE,
                    "core not available in this build",
                )
            }
            when (val r = AetherBridge.saveControlProfile(appHandle, encodeAether(profile))) {
                is AetherBridge.AetherResult.Success -> {
                    _state.update { it.copy(activeProfile = profile) }
                    AetherBridge.AetherResult.Success(Unit)
                }
                is AetherBridge.AetherResult.Err -> r
            }
        }

    suspend fun resetControlProfile(name: String): AetherBridge.AetherResult<Unit> =
        withContext(Dispatchers.Default) {
            if (appHandle == 0L) {
                return@withContext AetherBridge.AetherResult.Err(
                    AetherBridge.AETHER_ERR_UNAVAILABLE,
                    "core not available in this build",
                )
            }
            val result = AetherBridge.resetControlProfile(appHandle, name)
            refreshControlProfiles()
            result
        }

    // ------------------------------------------------------------------
    // Session state machine
    // ------------------------------------------------------------------

    suspend fun startSession(worldId: String, engineId: Int) = withContext(Dispatchers.Default) {
        when (_state.value.session) {
            is SessionState.Starting, is SessionState.Running, is SessionState.Paused -> {
                Log.w(TAG, "startSession ignored — a session is already active")
                return@withContext
            }
            SessionState.Idle, is SessionState.Failed -> Unit
        }
        if (appHandle == 0L) {
            // v0.1.0 bug (root cause of the false "not bundled" report):
            // appHandle==0 during first-run JRE extraction produced
            // Failed(UNAVAILABLE, "core not available"), which the session
            // screen then rendered as "APK does not include libaether_ffi.so"
            // — a false claim. Say what is actually happening.
            _state.update {
                it.copy(
                    session = SessionState.Failed(
                        AetherBridge.AETHER_ERR_UNAVAILABLE,
                        if (!AetherBridge.libraryLoaded) {
                            "native core not loaded: " +
                                (AetherBridge.libraryLoadError ?: "unknown")
                        } else if (!it.coreReady) {
                            "core is still initializing (first-run JRE extraction " +
                                "and app setup) — try again in a moment"
                        } else {
                            "core not available (app create failed): " +
                                (it.initError ?: "unknown")
                        },
                    )
                )
            }
            return@withContext
        }

        _state.update { it.copy(session = SessionState.Starting(worldId, engineId)) }
        startEventPolling() // drain early startup events, too

        val renderDistance = _state.value.settings?.graphics?.renderDistance
        val request = SessionStartRequest(
            worldId = worldId,
            renderDistance = renderDistance,
        )
        when (val r = AetherBridge.sessionStart(appHandle, engineId, encodeAether(request))) {
            is AetherBridge.AetherResult.Success -> {
                _state.update {
                    it.copy(session = SessionState.Running(worldId, engineId, engineName(engineId)))
                }
                startPerfTicker()
            }
            is AetherBridge.AetherResult.Err -> {
                cancelSessionJobs()
                // v0.1.0 bug (root cause of the false "not bundled" report):
                // the engine's REAL reason (e.g. "Horizon upstream not vendored
                // in this build…", or the Java engine's own unavailable message)
                // was dropped in favor of the generic statusText. Fetch the
                // core's aether_last_error and carry it into the UI state.
                val realReason = when (val e = AetherBridge.lastError()) {
                    is AetherBridge.AetherResult.Success -> e.value
                    else -> null
                }?.takeIf { it.isNotBlank() }
                val reason = realReason ?: r.message
                Log.w(TAG, "sessionStart(engine=$engineId) failed ${r.status}: $reason")
                _state.update { it.copy(session = SessionState.Failed(r.status, reason)) }
            }
        }
    }

    suspend fun pauseSession() = withContext(Dispatchers.Default) {
        val app = appHandle
        if (app == 0L) return@withContext
        when (val r = AetherBridge.sessionPause(app)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                when (val s = it.session) {
                    is SessionState.Running -> it.copy(session = s.asPaused())
                    else -> it
                }
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "sessionPause: ${r.status} ${r.message}")
        }
    }

    suspend fun resumeSession() = withContext(Dispatchers.Default) {
        val app = appHandle
        if (app == 0L) return@withContext
        when (val r = AetherBridge.sessionResume(app)) {
            is AetherBridge.AetherResult.Success -> _state.update {
                when (val s = it.session) {
                    is SessionState.Paused -> it.copy(session = s.asRunning())
                    else -> it
                }
            }
            is AetherBridge.AetherResult.Err -> Log.w(TAG, "sessionResume: ${r.status} ${r.message}")
        }
    }

    suspend fun stopSession() = withContext(Dispatchers.Default) {
        val app = appHandle
        if (app != 0L) {
            when (val r = AetherBridge.sessionStop(app)) {
                is AetherBridge.AetherResult.Success -> Unit
                is AetherBridge.AetherResult.Err ->
                    Log.w(TAG, "sessionStop: ${r.status} ${r.message}")
            }
        }
        endSession()
    }

    private fun engineName(engineId: Int): String =
        _state.value.engines.firstOrNull { it.id == engineId }?.name ?: "engine $engineId"

    private fun startEventPolling() {
        pollJob?.cancel()
        pollJob = scope.launch {
            while (isActive && appHandle != 0L) {
                when (val r = AetherBridge.pollEvent(appHandle)) {
                    is AetherBridge.AetherResult.Success -> handleEvent(r.value)
                    is AetherBridge.AetherResult.Err -> {
                        // AETHER_ERR_UNAVAILABLE == empty queue: the expected,
                        // harmless case. Anything else is worth one log line.
                        if (r.status != AetherBridge.AETHER_ERR_UNAVAILABLE) {
                            Log.w(TAG, "pollEvent: ${r.status} ${r.message}")
                        }
                    }
                }
                delay(EVENT_POLL_INTERVAL_MS)
            }
        }
    }

    private fun startPerfTicker() {
        perfJob?.cancel()
        perfJob = scope.launch {
            while (isActive && appHandle != 0L) {
                if (_state.value.session is SessionState.Running) {
                    when (val r = AetherBridge.perfSnapshotJson(appHandle)) {
                        is AetherBridge.AetherResult.Success -> {
                            parsePerfSnapshot(r.value)?.let { snapshot ->
                                _state.update { it.copy(perf = snapshot) }
                            }
                        }
                        is AetherBridge.AetherResult.Err -> {
                            if (r.status != AetherBridge.AETHER_ERR_UNAVAILABLE) {
                                Log.w(TAG, "perfSnapshot: ${r.status} ${r.message}")
                            }
                        }
                    }
                }
                delay(PERF_POLL_INTERVAL_MS)
            }
        }
    }

    private fun cancelSessionJobs() {
        pollJob?.cancel()
        pollJob = null
        perfJob?.cancel()
        perfJob = null
    }

    private fun endSession() {
        cancelSessionJobs()
        _state.update { it.copy(session = SessionState.Idle, perf = null) }
    }

    // ------------------------------------------------------------------
    // Event handling (poll model — JSON envelopes from the core)
    // ------------------------------------------------------------------

    private fun handleEvent(raw: String) {
        val envelope = parseEventEnvelope(raw) ?: run {
            Log.w(TAG, "unparseable event payload (len=${raw.length})")
            return
        }
        when (envelope.kind) {
            EventEnvelope.KIND_LOG -> {
                val payload = parsePayload<LogEventPayload>(envelope.payload)
                if (payload != null) pushLog("${payload.level}: ${payload.message}")
            }
            EventEnvelope.KIND_STATE -> {
                val payload = parsePayload<StateEventPayload>(envelope.payload)
                when (payload?.status?.lowercase()) {
                    "running" -> _state.update {
                        when (val s = it.session) {
                            is SessionState.Starting ->
                                it.copy(session = s.asRunning(engineName(s.engineId)))
                            is SessionState.Paused -> it.copy(session = s.asRunning())
                            else -> it
                        }
                    }
                    "paused" -> _state.update {
                        when (val s = it.session) {
                            is SessionState.Running -> it.copy(session = s.asPaused())
                            else -> it
                        }
                    }
                    "stopped", "exit", "exited" -> endSession()
                }
            }
            EventEnvelope.KIND_FRAME -> {
                val payload = parsePayload<PerfSnapshot>(envelope.payload)
                if (payload != null) _state.update { it.copy(perf = payload) }
            }
            EventEnvelope.KIND_WORLD_SAVED -> {
                val payload = parsePayload<WorldSavedEventPayload>(envelope.payload)
                pushLog("saved world: ${payload?.worldId ?: "?"}")
                scope.launch { refreshWorlds() }
            }
            EventEnvelope.KIND_ERROR -> {
                val payload = parsePayload<ErrorEventPayload>(envelope.payload)
                pushLog("error: ${payload?.message ?: "unknown core error"}")
            }
            EventEnvelope.KIND_EXIT -> {
                val payload = parsePayload<ExitEventPayload>(envelope.payload)
                pushLog("engine exit: ${payload?.reason ?: "no reason given"}")
                endSession()
            }
            else -> pushLog("event: ${envelope.kind}")
        }
    }

    private fun pushLog(line: String) {
        _state.update { it.copy(logs = (it.logs + line).takeLast(MAX_LOG_LINES)) }
    }

    // ------------------------------------------------------------------
    // Input plumbing (hot path — plain Int status, never throws)
    // ------------------------------------------------------------------

    fun sendTouch(phase: Int, x: Float, y: Float, pointerId: Long) {
        val app = appHandle
        if (app == 0L) return
        val status = AetherBridge.sendTouch(app, phase, x, y, pointerId)
        noteInputError("sendTouch", status)
    }

    fun sendKey(keycode: String, pressed: Boolean) {
        val app = appHandle
        if (app == 0L) return
        val status = AetherBridge.sendKey(app, keycode, pressed)
        noteInputError("sendKey", status)
    }

    fun sendLook(dx: Float, dy: Float) {
        val app = appHandle
        if (app == 0L) return
        val status = AetherBridge.sendLook(app, dx, dy)
        noteInputError("sendLook", status)
    }

    fun sendMove(x: Float, y: Float) {
        val app = appHandle
        if (app == 0L) return
        val status = AetherBridge.sendMove(app, x, y)
        noteInputError("sendMove", status)
    }

    /** Counted, throttled to one log line per 60 failures — never crashes. */
    private fun noteInputError(what: String, status: Int) {
        if (status == AetherBridge.AETHER_OK) return
        inputErrorCount++
        if (inputErrorCount % 60 == 1L) {
            Log.w(TAG, "input call $what failed ($status) — ${AetherBridge.statusText(status)}")
        }
    }
}

// ============================================================================
// Immutable app state exposed to the UI.
// ============================================================================

data class AppState(
    /** False when libaether_ffi.so could not be loaded (diagnostic UI). */
    val nativeAvailable: Boolean = true,
    val coreReady: Boolean = false,
    val coreVersion: String? = null,
    val initError: String? = null,
    val engines: List<EngineInfo> = emptyList(),
    val doctorJson: String? = null,
    val doctor: DoctorReport? = null,
    val worlds: List<WorldDescriptor> = emptyList(),
    val settings: AetherSettings? = null,
    val profiles: List<String> = emptyList(),
    val activeProfile: ControlProfile? = null,
    val session: SessionState = SessionState.Idle,
    val perf: PerfSnapshot? = null,
    val logs: List<String> = emptyList(),
)

/** Session lifecycle state machine mirrored from the core's engine state. */
sealed interface SessionState {
    /** No session: cold state or after stop/exit. */
    data object Idle : SessionState

    data class Starting(val worldId: String, val engineId: Int) : SessionState

    data class Running(
        val worldId: String,
        val engineId: Int,
        val engineName: String,
    ) : SessionState

    data class Paused(
        val worldId: String,
        val engineId: Int,
        val engineName: String,
    ) : SessionState

    data class Failed(val status: Int, val reason: String) : SessionState
}

private fun SessionState.Starting.asRunning(engineName: String): SessionState.Running =
    SessionState.Running(worldId, engineId, engineName)

private fun SessionState.Running.asPaused(): SessionState =
    SessionState.Paused(worldId, engineId, engineName)

private fun SessionState.Paused.asRunning(): SessionState =
    SessionState.Running(worldId, engineId, engineName)
