/*
 * Project Aether — C ABI boundary (AETHER_ABI_VERSION 1)
 *
 * This header is the stable, platform-neutral contract between the shared
 * Rust core (crate `aether-ffi`, built as `libaether_ffi.so` / `.dylib` /
 * xcframework) and the mobile frontends:
 *   - Android: Kotlin `external fun` bindings (JNI) — see apps/android
 *   - iOS:     Swift direct C calls via this header   — see apps/ios
 *
 * Design rules:
 *   1. All app handles are opaque int64 values (safe to hold in Java `long`
 *      and Swift `Int64`). 0 is never a valid handle.
 *   2. All rich data crosses the boundary as UTF-8 JSON payloads
 *      (serde_json on the Rust side, kotlinx-serialization / Codable on the
 *      mobile side), so ABI surface churn is minimal.
 *   3. Strings returned through `char** out` are allocated by Aether and must
 *      be released with `aether_free_string`. They are owned by the caller
 *      after the call returns.
 *   4. Every function returns an `aether_status`. Callers must check it.
 *   5. No function ever blocks for longer than an engine state transition;
 *      engine frames and long operations are reported through events.
 *
 * Rendering is NOT defined by this ABI: the engine owns its graphics
 * surface, created through the engine's own windowing backend (wgpu /
 * winit on Android ANativeWindow and iOS CAMetalLayer). This ABI carries
 * lifecycle, input, storage, configuration and telemetry only.
 */

#ifndef AETHER_H
#define AETHER_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define AETHER_ABI_VERSION 1

/* Status codes. */
typedef enum {
    AETHER_OK             = 0,   /* success                                   */
    AETHER_ERR_GENERIC    = 1,   /* unspecified failure (see aether_last_error) */
    AETHER_ERR_INVALID_ARG = 2,  /* null/empty/out-of-range argument           */
    AETHER_ERR_UNAVAILABLE = 3, /* engine or feature absent in this build     */
    AETHER_ERR_BAD_STATE  = 4,   /* wrong lifecycle state for this call       */
    AETHER_ERR_IO         = 5   /* filesystem/storage failure                */
} aether_status;

/* Engine ids (must match aether_api::EngineId discriminants). */
typedef enum {
    AETHER_ENGINE_NATIVE = 0,  /* Horizon native Rust engine (adapter)     */
    AETHER_ENGINE_JAVA   = 1,  /* Rust JVM execution engine (research)     */
    AETHER_ENGINE_TEST   = 2   /* LoopbackEngine diagnostic harness (dev)  */
} aether_engine_id;

/* Touch phases (must match aether_api::TouchPhase). */
typedef enum {
    AETHER_TOUCH_START  = 0,
    AETHER_TOUCH_MOVE   = 1,
    AETHER_TOUCH_END    = 2,
    AETHER_TOUCH_CANCEL = 3
} aether_touch_phase;

/* Engine event kinds delivered on the callback thread (and as JSON via
 * aether_poll_event for poll-based frontends such as JNI). */
typedef enum {
    AETHER_EVENT_LOG         = 0,  /* {"level":"info","message":"..."}   */
    AETHER_EVENT_STATE       = 1,  /* {"status":"Running"}               */
    AETHER_EVENT_FRAME       = 2,  /* perf snapshot JSON                 */
    AETHER_EVENT_WORLD_SAVED = 3,  /* {"world_id":"..."}                 */
    AETHER_EVENT_ERROR       = 4,  /* {"message":"..."}                  */
    AETHER_EVENT_EXIT        = 5   /* {"reason":"..."}                   */
} aether_event_kind;

/* Performance snapshot (structure ABI: fixed layout, no padding beyond
 * natural alignment; validated by tests on all supported targets).
 * Named `aether_perf_snapshot_t` because the accessor function carries
 * the `aether_perf_snapshot` name (C has one namespace for both). */
typedef struct aether_perf_snapshot {
    double fps;                    /* averaged over the sample window     */
    double frame_time_ms_avg;      /* mean frame time, milliseconds        */
    double one_percent_low_fps;    /* 1000 / p99 frame time               */
    double frame_time_ms_max;      /* worst frame time in window          */
    uint64_t rss_kb;               /* process resident memory             */
    uint32_t render_distance;      /* active render distance (chunks)     */
    int32_t thermal_state;         /* 0 unknown 1 nominal 2 fair
                                      3 serious 4 critical                */
} aether_perf_snapshot_t;

/* Event callback. `json_payload` is valid only for the duration of the call
 * and may be NULL for event kinds without a payload. Never block here: the
 * engine thread continues (or queues) while the callback runs. */
typedef void (*aether_event_callback)(int32_t kind,
                                      const char* json_payload,
                                      void* user_data);

/* ------------------------------------------------------------------ */
/* App lifecycle                                                       */
/* ------------------------------------------------------------------ */

/* Create the application core rooted at `root_path` (UTF-8). Creates the
 * directory tree if missing, loads settings (falling back to defaults when
 * malformed, per MTS-001 section 12) and returns a handle, or 0 on failure. */
int64_t aether_app_create(const char* root_path);

/* Destroy the app handle (stops any session first). */
void aether_app_destroy(int64_t app);

/* Build/version string of the core, e.g. "aether-core 0.1.0 (abi 1)". */
int32_t aether_version(char** out);

/* ------------------------------------------------------------------ */
/* Diagnostics                                                         */
/* ------------------------------------------------------------------ */

/* Environment + storage + engine report (the "doctor" JSON). */
int32_t aether_doctor(int64_t app, char** out_json);

/* Description of the most recent error on this thread. */
int32_t aether_last_error(char** out);

/* ------------------------------------------------------------------ */
/* Engines                                                             */
/* ------------------------------------------------------------------ */

/* JSON array of registered engines:
 * [{"id":0,"name":"Horizon native","version":"...","capabilities":{...}}] */
int32_t aether_engine_list(int64_t app, char** out_json);

/* Start a game session. `session_json`:
 * {"world_id":"my-world","mode":"Singleplayer","render_distance":8}
 * `cb` may be NULL. Callbacks fire on an engine-owned thread. */
int32_t aether_session_start(int64_t app, int32_t engine_id,
                             const char* session_json,
                             aether_event_callback cb, void* user_data);

int32_t aether_session_pause(int64_t app);
int32_t aether_session_resume(int64_t app);
int32_t aether_session_stop(int64_t app);

/* ------------------------------------------------------------------ */
/* Input (only valid while a session is Running or Paused)             */
/* ------------------------------------------------------------------ */

/* Touch event in *screen-normalized* coordinates (0.0–1.0, origin
 * top-left, portrait-agnostic logical viewport). The core's control layer
 * maps it onto the active control profile. */
int32_t aether_send_touch(int64_t app, int32_t phase,
                          float x, float y, int64_t pointer_id);

/* Key by logical name ("Space", "Escape", ...), pressed = 1/0. */
int32_t aether_send_key(int64_t app, const char* keycode, int32_t pressed);

/* Camera look delta in normalized units (already sensitivity-adjusted by
 * the caller or raw; the core applies its own sensitivity). */
int32_t aether_send_look(int64_t app, float dx, float dy);

/* Virtual joystick vector, clamped to unit circle. */
int32_t aether_send_move(int64_t app, float x, float y);

/* ------------------------------------------------------------------ */
/* Performance                                                          */
/* ------------------------------------------------------------------ */

int32_t aether_perf_snapshot(int64_t app, aether_perf_snapshot_t* out);

/* Drain one queued engine event (poll model, used from JNI where callbacks
 * across the JVM boundary are awkward). `*out` receives a JSON string;
 * returns AETHER_ERR_UNAVAILABLE when the queue is empty (out untouched). */
int32_t aether_poll_event(int64_t app, char** out);

/* ------------------------------------------------------------------ */
/* Worlds                                                              */
/* ------------------------------------------------------------------ */

int32_t aether_list_worlds(int64_t app, char** out_json);

/* create_json: {"name":"My world","game_mode":"Survival","seed":1234}
 * (seed optional). out_json receives the created WorldDescriptor. */
int32_t aether_create_world(int64_t app, const char* create_json,
                            char** out_json);

int32_t aether_delete_world(int64_t app, const char* world_id);
int32_t aether_backup_world(int64_t app, const char* world_id);

/* ------------------------------------------------------------------ */
/* Control profiles                                                    */
/* ------------------------------------------------------------------ */

int32_t aether_list_control_profiles(int64_t app, char** out_json);
int32_t aether_get_control_profile(int64_t app, const char* name,
                                   char** out_json);
int32_t aether_save_control_profile(int64_t app, const char* profile_json);
int32_t aether_reset_control_profile(int64_t app, const char* name);

/* ------------------------------------------------------------------ */
/* Settings                                                            */
/* ------------------------------------------------------------------ */

int32_t aether_get_settings(int64_t app, char** out_json);
int32_t aether_save_settings(int64_t app, const char* settings_json);

/* ------------------------------------------------------------------ */
/* Memory                                                             */
/* ------------------------------------------------------------------ */

void aether_free_string(char* s);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* AETHER_H */
