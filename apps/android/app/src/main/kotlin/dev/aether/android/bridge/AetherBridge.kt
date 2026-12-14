@file:Suppress("MemberVisibilityCanBePrivate")

package dev.aether.android.bridge

import android.util.Log

/**
 * JNI boundary for the Project Aether Rust core (`libaether_ffi.so`), generated
 * against platform/include/aether.h (AETHER_ABI_VERSION 1).
 *
 * Binding contract (mirrors the header exactly):
 *  - opaque app handles: C `int64_t`  <->  Kotlin `Long` (0 is never valid);
 *  - status codes:       C `int32_t`  <->  Kotlin `Int` (every call checked);
 *  - input strings:      C `const char*` <-> Kotlin `String` (modified UTF-8);
 *  - `char** out` params: two-call pattern with an opaque string handle —
 *      1. `external fun aether_xxx(app..., out: LongArray): Int` — on
 *         AETHER_OK the native pointer is written into `out[0]`;
 *      2. `aether_string_read(handle: Long): String` — an EXTRA export the
 *         Rust side provides alongside the header, which copies the buffer
 *         into a JVM string (safe to call from any thread, no JNIEnv magic);
 *      3. `aether_free_string(handle: Long)` — the header's own release call.
 *    Callers MUST free every handle they successfully read.
 *  - callbacks are NOT bound: this frontend uses the polling model
 *    (`aether_poll_event`) — see AetherRepository for the poll loop.
 *  - the C struct `aether_perf_snapshot` cannot be mapped through JNI, so the
 *    Rust side additionally exports `aether_perf_snapshot_json(app, out)` which
 *    serializes the same struct as JSON through the out-handle pattern above.
 *
 * Error philosophy: the raw `external fun`s are thin and can throw
 * `UnsatisfiedLinkError` when the native library is missing from a build. The
 * camelCase wrapper methods below never throw — they return
 * [AetherResult] values so the UI can surface failures without crashing.
 */
object AetherBridge {

    private const val TAG = "AetherBridge"

    // ------------------------------------------------------------------
    // aether_status
    // ------------------------------------------------------------------
    const val AETHER_OK = 0
    const val AETHER_ERR_GENERIC = 1
    const val AETHER_ERR_INVALID_ARG = 2
    const val AETHER_ERR_UNAVAILABLE = 3
    const val AETHER_ERR_BAD_STATE = 4
    const val AETHER_ERR_IO = 5

    // ------------------------------------------------------------------
    // aether_engine_id
    // ------------------------------------------------------------------
    const val AETHER_ENGINE_NATIVE = 0
    const val AETHER_ENGINE_JAVA = 1
    const val AETHER_ENGINE_TEST = 2

    // ------------------------------------------------------------------
    // aether_touch_phase
    // ------------------------------------------------------------------
    const val AETHER_TOUCH_START = 0
    const val AETHER_TOUCH_MOVE = 1
    const val AETHER_TOUCH_END = 2
    const val AETHER_TOUCH_CANCEL = 3

    // ------------------------------------------------------------------
    // aether_event_kind (reference values; events arrive as JSON envelopes)
    // ------------------------------------------------------------------
    const val AETHER_EVENT_LOG = 0
    const val AETHER_EVENT_STATE = 1
    const val AETHER_EVENT_FRAME = 2
    const val AETHER_EVENT_WORLD_SAVED = 3
    const val AETHER_EVENT_ERROR = 4
    const val AETHER_EVENT_EXIT = 5

    /**
     * True once `System.loadLibrary("aether_ffi")` succeeded. False in builds
     * that ship without the native core — the UI routes to an honest
     * "Native core could not load" diagnostic (with the real reason)
     * instead of crashing.
     */
    @Volatile
    var libraryLoaded: Boolean = false
        private set

    /**
     * The REAL reason `System.loadLibrary("aether_ffi")` failed (exception
     * class + message), or null when the load succeeded. v0.1.0 swallowed
     * this behind a generic "not bundled" screen; it is now logged with the
     * original stack trace at startup AND shown on the diagnostic screen so
     * a genuine load failure is never hidden behind a fallback.
     */
    @Volatile
    var libraryLoadError: String? = null
        private set

    init {
        // Loading is guarded: a debug APK without jniLibs must still open.
        // The failure is NEVER swallowed silently: logged with the original
        // stack trace and preserved for the diagnostic UI.
        libraryLoaded = try {
            System.loadLibrary("aether_ffi")
            true
        } catch (t: Throwable) {
            libraryLoadError = "${t.javaClass.simpleName}: ${t.message}"
            Log.e(
                TAG,
                "System.loadLibrary(\"aether_ffi\") failed — diagnostic screen " +
                    "will show: $libraryLoadError",
                t,
            )
            false
        }
        if (libraryLoaded) {
            Log.i(TAG, "System.loadLibrary(\"aether_ffi\") OK — native core bundled")
        }
    }

    // ------------------------------------------------------------------
    // Raw external declarations — names/signatures match aether.h EXACTLY
    // (callback params dropped for the poll-based JNI frontend; out-handles
    // are LongArray[1]).
    // ------------------------------------------------------------------

    // App lifecycle
    external fun aether_app_create(root: String): Long
    external fun aether_app_destroy(app: Long)
    external fun aether_version(out: LongArray): Int

    // Diagnostics
    external fun aether_doctor(app: Long, out: LongArray): Int
    external fun aether_last_error(out: LongArray): Int

    // Engines + sessions (cb/user_data intentionally unbound — polling model)
    external fun aether_engine_list(app: Long, out: LongArray): Int
    external fun aether_session_start(app: Long, engine_id: Int, session_json: String): Int
    external fun aether_session_pause(app: Long): Int
    external fun aether_session_resume(app: Long): Int
    external fun aether_session_stop(app: Long): Int

    // Input (hot path — raw Int status to avoid per-event allocations)
    external fun aether_send_touch(app: Long, phase: Int, x: Float, y: Float, pointer: Long): Int
    external fun aether_send_key(app: Long, keycode: String, pressed: Int): Int
    external fun aether_send_look(app: Long, dx: Float, dy: Float): Int
    external fun aether_send_move(app: Long, x: Float, y: Float): Int

    // Performance — see file KDoc: the Rust side additionally exports the JSON
    // variant because C structs cannot cross JNI directly.
    external fun aether_perf_snapshot_json(app: Long, out: LongArray): Int

    // Event polling (AETHER_ERR_UNAVAILABLE == empty queue, out untouched)
    external fun aether_poll_event(app: Long, out: LongArray): Int

    // Worlds
    external fun aether_list_worlds(app: Long, out: LongArray): Int
    external fun aether_create_world(app: Long, create_json: String, out: LongArray): Int
    external fun aether_delete_world(app: Long, world_id: String): Int
    external fun aether_backup_world(app: Long, world_id: String): Int

    // Control profiles
    external fun aether_list_control_profiles(app: Long, out: LongArray): Int
    external fun aether_get_control_profile(app: Long, name: String, out: LongArray): Int
    external fun aether_save_control_profile(app: Long, profile_json: String): Int
    external fun aether_reset_control_profile(app: Long, name: String): Int

    // Settings
    external fun aether_get_settings(app: Long, out: LongArray): Int
    external fun aether_save_settings(app: Long, settings_json: String): Int

    // String-handle helpers: aether_free_string is in the header;
    // aether_string_read is the documented extra Rust export (see file KDoc).
    external fun aether_string_read(handle: Long): String
    external fun aether_free_string(handle: Long)

    // ------------------------------------------------------------------
    // Typed result wrapper
    // ------------------------------------------------------------------

    /** Sealed, allocation-light result for every FFI call. */
    sealed class AetherResult<out T> {
        data class Success<T>(val value: T) : AetherResult<T>()
        data class Err(val status: Int, val message: String) : AetherResult<Nothing>()

        val isSuccess: Boolean get() = this is Success

        fun valueOrNull(): T? = (this as? Success<T>)?.value

        companion object {
            fun <T> ok(value: T): AetherResult<T> = Success(value)
            fun err(status: Int, message: String): AetherResult<Nothing> = Err(status, message)
        }
    }

    /** Maps a success value, passing errors through unchanged. */
    fun <T, R> map(result: AetherResult<T>, transform: (T) -> R): AetherResult<R> =
        when (result) {
            is AetherResult.Success -> AetherResult.Success(transform(result.value))
            is AetherResult.Err -> result
        }

    /** Human-readable one-liner for an `aether_status` code. */
    fun statusText(status: Int): String = when (status) {
        AETHER_OK -> "ok"
        AETHER_ERR_GENERIC -> "generic error (see aether_last_error)"
        AETHER_ERR_INVALID_ARG -> "invalid argument"
        AETHER_ERR_UNAVAILABLE -> "engine or feature unavailable in this build"
        AETHER_ERR_BAD_STATE -> "wrong lifecycle state for this call"
        AETHER_ERR_IO -> "filesystem/storage error"
        else -> "unknown status $status"
    }

    private val notLoaded: AetherResult<Nothing> =
        AetherResult.Err(AETHER_ERR_UNAVAILABLE, "libaether_ffi.so is not bundled in this build")

    // ------------------------------------------------------------------
    // Safe wrappers — never throw; every status is surfaced as Err.
    // ------------------------------------------------------------------

    /** @return app handle, or 0 on failure (per the header's contract). */
    fun appCreate(rootPath: String): Long =
        if (!libraryLoaded) 0L
        else try { aether_app_create(rootPath) } catch (t: Throwable) { 0L }

    fun appDestroy(app: Long) {
        if (libraryLoaded && app != 0L) {
            try { aether_app_destroy(app) } catch (_: Throwable) { /* best-effort teardown */ }
        }
    }

    fun version(): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_version(out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_version failed: ${t.message}")
        }
    }

    fun doctor(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_doctor(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_doctor failed: ${t.message}")
        }
    }

    fun lastError(): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_last_error(out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_last_error failed: ${t.message}")
        }
    }

    fun engineList(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_engine_list(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_engine_list failed: ${t.message}")
        }
    }

    fun sessionStart(app: Long, engineId: Int, sessionJson: String): AetherResult<Unit> {
        if (!libraryLoaded) return notLoaded
        return try { unit(aether_session_start(app, engineId, sessionJson)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_session_start failed: ${t.message}")
        }
    }

    fun sessionPause(app: Long): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_session_pause(app)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_session_pause failed: ${t.message}")
        }

    fun sessionResume(app: Long): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_session_resume(app)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_session_resume failed: ${t.message}")
        }

    fun sessionStop(app: Long): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_session_stop(app)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_session_stop failed: ${t.message}")
        }

    fun listWorlds(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_list_worlds(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_list_worlds failed: ${t.message}")
        }
    }

    fun createWorld(app: Long, createJson: String): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_create_world(app, createJson, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_create_world failed: ${t.message}")
        }
    }

    fun deleteWorld(app: Long, worldId: String): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_delete_world(app, worldId)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_delete_world failed: ${t.message}")
        }

    fun backupWorld(app: Long, worldId: String): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_backup_world(app, worldId)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_backup_world failed: ${t.message}")
        }

    fun listControlProfiles(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_list_control_profiles(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_list_control_profiles failed: ${t.message}")
        }
    }

    fun getControlProfile(app: Long, name: String): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_get_control_profile(app, name, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_get_control_profile failed: ${t.message}")
        }
    }

    fun saveControlProfile(app: Long, profileJson: String): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_save_control_profile(app, profileJson)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_save_control_profile failed: ${t.message}")
        }

    fun resetControlProfile(app: Long, name: String): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_reset_control_profile(app, name)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_reset_control_profile failed: ${t.message}")
        }

    fun getSettings(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_get_settings(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_get_settings failed: ${t.message}")
        }
    }

    fun saveSettings(app: Long, settingsJson: String): AetherResult<Unit> =
        if (!libraryLoaded) notLoaded
        else try { unit(aether_save_settings(app, settingsJson)) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_save_settings failed: ${t.message}")
        }

    fun perfSnapshotJson(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_perf_snapshot_json(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_perf_snapshot_json failed: ${t.message}")
        }
    }

    /**
     * Drains ONE queued engine event as a JSON envelope string.
     * [AetherResult.Err] with status [AETHER_ERR_UNAVAILABLE] simply means the
     * queue is empty — the repository's poll loop treats it as a no-op.
     */
    fun pollEvent(app: Long): AetherResult<String> {
        if (!libraryLoaded) return notLoaded
        return try { val out = LongArray(1); outString(aether_poll_event(app, out), out) } catch (t: Throwable) {
            AetherResult.Err(AETHER_ERR_GENERIC, "aether_poll_event failed: ${t.message}")
        }
    }

    // ------------------------------------------------------------------
    // Raw input wrappers — hot path, returns the bare status code.
    // The repository counts non-zero statuses without crashing.
    // ------------------------------------------------------------------

    fun sendTouch(app: Long, phase: Int, x: Float, y: Float, pointer: Long): Int =
        if (!libraryLoaded || app == 0L) AETHER_ERR_UNAVAILABLE
        else try { aether_send_touch(app, phase, x, y, pointer) } catch (t: Throwable) {
            AETHER_ERR_GENERIC
        }

    fun sendKey(app: Long, keycode: String, pressed: Boolean): Int =
        if (!libraryLoaded || app == 0L) AETHER_ERR_UNAVAILABLE
        else try { aether_send_key(app, keycode, if (pressed) 1 else 0) } catch (t: Throwable) {
            AETHER_ERR_GENERIC
        }

    fun sendLook(app: Long, dx: Float, dy: Float): Int =
        if (!libraryLoaded || app == 0L) AETHER_ERR_UNAVAILABLE
        else try { aether_send_look(app, dx, dy) } catch (t: Throwable) {
            AETHER_ERR_GENERIC
        }

    fun sendMove(app: Long, x: Float, y: Float): Int =
        if (!libraryLoaded || app == 0L) AETHER_ERR_UNAVAILABLE
        else try { aether_send_move(app, x, y) } catch (t: Throwable) {
            AETHER_ERR_GENERIC
        }

    // ------------------------------------------------------------------
    // Internals
    // ------------------------------------------------------------------

    /** Converts a status + out[0] handle into a fully-owned Kotlin string. */
    private fun outString(status: Int, out: LongArray): AetherResult<String> {
        if (status != AETHER_OK) return AetherResult.Err(status, statusText(status))
        val handle = out.getOrElse(0) { 0L }
        if (handle == 0L) {
            return AetherResult.Err(AETHER_ERR_GENERIC, "core returned a null string handle")
        }
        return try {
            val value = aether_string_read(handle)
            AetherResult.Success(value)
        } finally {
            // The header: caller owns out strings after the call returns.
            aether_free_string(handle)
        }
    }

    private fun unit(status: Int): AetherResult<Unit> =
        if (status == AETHER_OK) AetherResult.Success(Unit)
        else AetherResult.Err(status, statusText(status))
}
