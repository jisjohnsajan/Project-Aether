//! JNI glue for Android (feature `android-jni`).
//!
//! Implements every `external fun` declared by
//! `dev.aether.android.bridge.AetherBridge` (apps/android) as a JNI
//! native method, delegating to the C ABI of this crate. JNI symbol
//! mangling: `dev.aether.android.bridge.AetherBridge.aether_app_create`
//! becomes
//! `Java_dev_aether_android_bridge_AetherBridge_aether_1app_1create`
//! (each `_` in a method name escapes as `_1`).
//!
//! String transfer uses the out-handle pattern AetherBridge documents:
//! 1. an out-array call writes a native handle into `out[0]`;
//! 2. `aether_string_read(handle)` copies it into a JVM string;
//! 3. `aether_free_string(handle)` releases the native allocation.
//! Handles live in a global registry keyed by the allocation address.
//!
//! NoJNIEnv business logic lives here — marshaling only.

use crate::*;
use jni::objects::{JLongArray, JObject, JString, ReleaseMode};
use jni::sys::{jfloat, jint, jlong, jstring};
use jni::JNIEnv;
use std::collections::HashMap;
use std::ffi::{c_char, CString};
use std::sync::{Mutex, OnceLock};

// ----------------------------------------------------------------------
// String-handle registry
// ----------------------------------------------------------------------

fn strings() -> &'static Mutex<HashMap<i64, CString>> {
    static STRINGS: OnceLock<Mutex<HashMap<i64, CString>>> = OnceLock::new();
    STRINGS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Move a C ABI out-string into the registry; returns its handle.
unsafe fn register_out_string(ptr: *mut c_char) -> Option<i64> {
    if ptr.is_null() {
        return None;
    }
    let c = unsafe { CString::from_raw(ptr) };
    let handle = c.as_ptr() as i64;
    if let Ok(mut map) = strings().lock() {
        map.insert(handle, c);
    }
    Some(handle)
}

fn read_registered(handle: i64) -> Option<String> {
    let map = strings().lock().ok()?;
    map.get(&handle).map(|c| c.to_string_lossy().into_owned())
}

fn free_registered(handle: i64) {
    if let Ok(mut map) = strings().lock() {
        map.remove(&handle); // dropping the CString frees it
    }
}

// ----------------------------------------------------------------------
// JNI helpers
// ----------------------------------------------------------------------

fn from_jstring(env: &mut JNIEnv<'_>, js: &JString<'_>) -> Option<String> {
    env.get_string(js)
        .ok()
        .map(|java| <String as From<_>>::from(java))
}

fn to_jstring(env: &mut JNIEnv<'_>, text: String) -> jstring {
    match env.new_string(&text) {
        Ok(s) => s.as_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn set_out_handle(env: &mut JNIEnv<'_>, out: &JLongArray<'_>, handle: i64) {
    // SAFETY: the array is a valid JVM reference for the duration of this
    // call; CopyBack writes our single element back on release.
    if let Ok(mut elems) = unsafe {
        env.get_array_elements(out, ReleaseMode::CopyBack)
    } {
        if !elems.is_empty() {
            elems[0] = handle;
        }
    }
}

/// Calls a C ABI string-out function and publishes the handle to Kotlin.
/// Returns the raw status; `out[0]` is set only on success.
unsafe fn call_out_fn(
    env: &mut JNIEnv<'_>,
    out: &JLongArray<'_>,
    f: impl FnOnce(*mut *mut c_char) -> i32,
) -> jint {
    let mut ptr: *mut c_char = std::ptr::null_mut();
    let status = f(&mut ptr);
    if status == AETHER_OK {
        if let Some(handle) = unsafe { register_out_string(ptr) } {
            set_out_handle(env, out, handle);
        }
    }
    status
}

// ----------------------------------------------------------------------
// App lifecycle
// ----------------------------------------------------------------------

// aether_app_create
#[no_mangle]
pub extern "system" fn Java_dev_aether_android_bridge_AetherBridge_aether_1app_1create<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    root: JString<'local>,
) -> jlong {
    let Some(root) = from_jstring(&mut env, &root) else {
        return 0;
    };
    match CString::new(root) {
        Ok(c) => unsafe { aether_app_create(c.as_ptr()) },
        Err(_) => 0,
    }
}

// aether_app_destroy
#[no_mangle]
pub extern "system" fn Java_dev_aether_android_bridge_AetherBridge_aether_1app_1destroy<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
) {
    unsafe { aether_app_destroy(app) };
}

// aether_version
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1version<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_version(p)) }
}

// aether_last_error
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1last_1error<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_last_error(p)) }
}

// aether_doctor
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1doctor<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_doctor(app, p)) }
}

// ----------------------------------------------------------------------
// Engines & sessions (callbacks dropped: Kotlin uses the poll channel)
// ----------------------------------------------------------------------

// aether_engine_list
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1engine_1list<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_engine_list(app, p)) }
}

// aether_session_start
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1session_1start<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    engine_id: jint,
    session_json: JString<'local>,
) -> jint {
    let Some(json) = from_jstring(&mut env, &session_json) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(json) {
        Ok(c) => unsafe {
            aether_session_start(app, engine_id, c.as_ptr(), None, std::ptr::null_mut())
        },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_session_pause
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1session_1pause<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
) -> jint {
    unsafe { aether_session_pause(app) }
}

// aether_session_resume
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1session_1resume<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
) -> jint {
    unsafe { aether_session_resume(app) }
}

// aether_session_stop
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1session_1stop<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
) -> jint {
    unsafe { aether_session_stop(app) }
}

// ----------------------------------------------------------------------
// Input
// ----------------------------------------------------------------------

// aether_send_touch
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1send_1touch<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    phase: jint,
    x: jfloat,
    y: jfloat,
    pointer: jlong,
) -> jint {
    unsafe { aether_send_touch(app, phase, x, y, pointer) }
}

// aether_send_key
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1send_1key<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    keycode: JString<'local>,
    pressed: jint,
) -> jint {
    let Some(key) = from_jstring(&mut env, &keycode) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(key) {
        Ok(c) => unsafe { aether_send_key(app, c.as_ptr(), pressed) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_send_look
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1send_1look<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    dx: jfloat,
    dy: jfloat,
) -> jint {
    unsafe { aether_send_look(app, dx, dy) }
}

// aether_send_move
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1send_1move<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    x: jfloat,
    y: jfloat,
) -> jint {
    unsafe { aether_send_move(app, x, y) }
}

// ----------------------------------------------------------------------
// Performance (JSON via out-handle: C structs cannot cross JNI)
// ----------------------------------------------------------------------

// aether_perf_snapshot_json
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1perf_1snapshot_1json<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    let mut snap = std::mem::MaybeUninit::<AetherPerfSnapshot>::uninit();
    let status = unsafe { aether_perf_snapshot(app, snap.as_mut_ptr()) };
    if status != AETHER_OK {
        return status;
    }
    let s = unsafe { snap.assume_init() };
    let json = serde_json::json!({
        "fps": s.fps,
        "frame_time_ms_avg": s.frame_time_ms_avg,
        "one_percent_low_fps": s.one_percent_low_fps,
        "frame_time_ms_max": s.frame_time_ms_max,
        "rss_kb": s.rss_kb,
        "render_distance": s.render_distance,
        "thermal_state": s.thermal_state,
    });
    match CString::new(json.to_string()) {
        Ok(c) => {
            let handle = c.as_ptr() as i64;
            if let Ok(mut map) = strings().lock() {
                map.insert(handle, c);
            }
            set_out_handle(&mut env, &out, handle);
            AETHER_OK
        }
        Err(_) => AETHER_ERR_GENERIC,
    }
}

// ----------------------------------------------------------------------
// Event polling
// ----------------------------------------------------------------------

// aether_poll_event
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1poll_1event<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_poll_event(app, p)) }
}

// ----------------------------------------------------------------------
// Worlds
// ----------------------------------------------------------------------

// aether_list_worlds
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1list_1worlds<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_list_worlds(app, p)) }
}

// aether_create_world
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1create_1world<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    create_json: JString<'local>,
    out: JLongArray<'local>,
) -> jint {
    let Some(json) = from_jstring(&mut env, &create_json) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(json) {
        Ok(c) => unsafe { call_out_fn(&mut env, &out, |p| aether_create_world(app, c.as_ptr(), p)) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_delete_world
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1delete_1world<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    world_id: JString<'local>,
) -> jint {
    let Some(id) = from_jstring(&mut env, &world_id) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(id) {
        Ok(c) => unsafe { aether_delete_world(app, c.as_ptr()) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_backup_world
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1backup_1world<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    world_id: JString<'local>,
) -> jint {
    let Some(id) = from_jstring(&mut env, &world_id) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(id) {
        Ok(c) => unsafe { aether_backup_world(app, c.as_ptr()) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// ----------------------------------------------------------------------
// Control profiles
// ----------------------------------------------------------------------

// aether_list_control_profiles
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1list_1control_1profiles<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_list_control_profiles(app, p)) }
}

// aether_get_control_profile
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1get_1control_1profile<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    name: JString<'local>,
    out: JLongArray<'local>,
) -> jint {
    let Some(name) = from_jstring(&mut env, &name) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(name) {
        Ok(c) => unsafe { call_out_fn(&mut env, &out, |p| aether_get_control_profile(app, c.as_ptr(), p)) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_save_control_profile
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1save_1control_1profile<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    profile_json: JString<'local>,
) -> jint {
    let Some(json) = from_jstring(&mut env, &profile_json) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(json) {
        Ok(c) => unsafe { aether_save_control_profile(app, c.as_ptr()) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// aether_reset_control_profile
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1reset_1control_1profile<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    name: JString<'local>,
) -> jint {
    let Some(name) = from_jstring(&mut env, &name) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(name) {
        Ok(c) => unsafe { aether_reset_control_profile(app, c.as_ptr()) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// ----------------------------------------------------------------------
// Settings
// ----------------------------------------------------------------------

// aether_get_settings
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1get_1settings<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    out: JLongArray<'local>,
) -> jint {
    unsafe { call_out_fn(&mut env, &out, |p| aether_get_settings(app, p)) }
}

// aether_save_settings
#[no_mangle]
pub unsafe extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1save_1settings<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    app: jlong,
    settings_json: JString<'local>,
) -> jint {
    let Some(json) = from_jstring(&mut env, &settings_json) else {
        return AETHER_ERR_INVALID_ARG;
    };
    match CString::new(json) {
        Ok(c) => unsafe { aether_save_settings(app, c.as_ptr()) },
        Err(_) => AETHER_ERR_INVALID_ARG,
    }
}

// ----------------------------------------------------------------------
// String-handle helpers (the "extra exports" AetherBridge documents)
// ----------------------------------------------------------------------

// aether_string_read
#[no_mangle]
pub extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1string_1read<'local>(
    mut env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    handle: jlong,
) -> jstring {
    match read_registered(handle) {
        Some(text) => to_jstring(&mut env, text),
        None => std::ptr::null_mut(),
    }
}

// aether_free_string
#[no_mangle]
pub extern "system" fn
Java_dev_aether_android_bridge_AetherBridge_aether_1free_1string<'local>(
    _env: JNIEnv<'local>,
    _thiz: JObject<'local>,
    handle: jlong,
) {
    free_registered(handle);
}
