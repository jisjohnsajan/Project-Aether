//! # aether-ffi
//!
//! The C ABI of Project Aether (contract: `platform/include/aether.h`)
//! plus the JNI adapter for Android (`android-jni` feature).
//!
//! ABI rules honored here:
//! * app handles are opaque `int64_t` values into a global registry;
//! * rich data crosses as UTF-8 JSON strings, owned by the caller after
//!   `aether_free_string`;
//! * every call returns an `aether_status` code;
//! * the last error message is available per-thread via
//!   `aether_last_error`;
//! * no call blocks longer than an engine state transition — frames arrive
//!   through the event callback / poll channel.
//!
//! The JNI glue (module [`jni_glue`], feature `android-jni`) wraps these
//! same operations for Kotlin `external fun` bindings without any JNI
//! magic in the application code.

use aether_core::{AetherApp, CreateWorldRequest};
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// AETHER_ABI_VERSION (aether.h)
pub const AETHER_ABI_VERSION: i32 = 1;

pub const AETHER_OK: i32 = 0;
pub const AETHER_ERR_GENERIC: i32 = 1;
pub const AETHER_ERR_INVALID_ARG: i32 = 2;
pub const AETHER_ERR_UNAVAILABLE: i32 = 3;
pub const AETHER_ERR_BAD_STATE: i32 = 4;
pub const AETHER_ERR_IO: i32 = 5;

// ----------------------------------------------------------------------
// App handle registry
// ----------------------------------------------------------------------

static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);
static APPS: OnceLock<Mutex<HashMap<i64, Arc<Mutex<AetherApp>>>>> = OnceLock::new();

fn apps() -> &'static Mutex<HashMap<i64, Arc<Mutex<AetherApp>>>> {
    APPS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn app_arc(handle: i64) -> Option<Arc<Mutex<AetherApp>>> {
    apps().lock().ok()?.get(&handle).cloned()
}

// ----------------------------------------------------------------------
// Per-thread last error
// ----------------------------------------------------------------------

thread_local! {
    static LAST_ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn set_error(message: impl Into<String>) {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = Some(message.into());
    });
}

fn take_error() -> String {
    LAST_ERROR.with(|slot| slot.borrow_mut().take().unwrap_or_else(|| "unknown error".into()))
}

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

unsafe fn cstr<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    std::str::from_utf8(unsafe { CStr::from_ptr(ptr) }.to_bytes()).ok()
}

unsafe fn write_out(out: *mut *mut c_char, text: String) -> i32 {
    if out.is_null() {
        set_error("out parameter is null");
        return AETHER_ERR_INVALID_ARG;
    }
    match CString::new(text) {
        Ok(c) => {
            unsafe { *out = c.into_raw() };
            AETHER_OK
        }
        Err(_) => {
            set_error("payload contained a NUL byte");
            AETHER_ERR_GENERIC
        }
    }
}

fn json_out<T: serde::Serialize>(
    out: *mut *mut c_char,
    value: Result<T, aether_core::AppError>,
) -> i32 {
    match value {
        Ok(v) => match serde_json::to_string(&v) {
            Ok(text) => unsafe { write_out(out, text) },
            Err(e) => {
                set_error(format!("serialize: {e}"));
                AETHER_ERR_GENERIC
            }
        },
        Err(e) => {
            set_error(e.to_string());
            status_of(&e)
        }
    }
}

fn status_of(e: &aether_core::AppError) -> i32 {
    match e {
        aether_core::AppError::InvalidArg(_) => AETHER_ERR_INVALID_ARG,
        aether_core::AppError::Engine(err) => err.status_code(),
        aether_core::AppError::Io(_) => AETHER_ERR_IO,
        _ => AETHER_ERR_GENERIC,
    }
}
macro_rules! with_app {
    ($handle:expr, $app:ident => $body:expr) => {{
        let arc = match app_arc($handle) {
            Some(arc) => arc,
            None => {
                set_error(format!("invalid app handle {}", $handle));
                return AETHER_ERR_INVALID_ARG;
            }
        };
        let mut guard = match arc.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let $app = &mut *guard;
        $body
    }};
}

// ----------------------------------------------------------------------
// App lifecycle
// ----------------------------------------------------------------------

/// SAFETY: `root_path` must be a valid NUL-terminated UTF-8 string or NULL.
#[no_mangle]
pub unsafe extern "C" fn aether_app_create(root_path: *const c_char) -> i64 {
    let Some(root) = (unsafe { cstr(root_path) }) else {
        set_error("root_path is null or not valid UTF-8");
        return 0;
    };
    if root.is_empty() {
        set_error("root_path is empty");
        return 0;
    }
    let root = std::path::PathBuf::from(root);
    match AetherApp::open(root) {
        Ok(app) => {
            let handle = NEXT_HANDLE.fetch_add(1, Ordering::SeqCst);
            apps().lock().unwrap_or_else(|p| p.into_inner()).insert(handle, Arc::new(Mutex::new(app)));
            handle
        }
        Err(e) => {
            set_error(e.to_string());
            0
        }
    }
}

/// SAFETY: `app` must be a handle returned by `aether_app_create` and not
/// used afterwards.
#[no_mangle]
pub unsafe extern "C" fn aether_app_destroy(app: i64) {
    if let Some(arc) = apps().lock().unwrap_or_else(|p| p.into_inner()).remove(&app) {
        // stop any session before dropping
        if let Ok(mut guard) = arc.lock() {
            let _ = guard.stop();
            let _ = guard.set_external_forwarder(None);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn aether_version(out: *mut *mut c_char) -> i32 {
    let text = format!("{} (abi {AETHER_ABI_VERSION})", AetherApp::version());
    unsafe { write_out(out, text) }
}

#[no_mangle]
pub unsafe extern "C" fn aether_last_error(out: *mut *mut c_char) -> i32 {
    let text = take_error();
    unsafe { write_out(out, text) }
}

// ----------------------------------------------------------------------
// Diagnostics
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_doctor(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => { json_out(out, Ok(a.doctor())) })
}

// ----------------------------------------------------------------------
// Engines
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_engine_list(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => { json_out(out, Ok(a.engine_list())) })
}

/// The `session_json` payload: {"world_id":"x","render_distance":8}.
#[derive(serde::Deserialize)]
struct SessionJson {
    world_id: String,
    #[serde(default)]
    render_distance: Option<u8>,
}

/// SAFETY: `session_json` must be valid NUL-terminated UTF-8 JSON.
/// `cb` may be NULL; `user_data` is passed through verbatim and must
/// outlive the session.
#[no_mangle]
pub unsafe extern "C" fn aether_session_start(
    app: i64,
    engine_id: i32,
    session_json: *const c_char,
    cb: Option<extern "C" fn(i32, *const c_char, *mut std::ffi::c_void)>,
    user_data: *mut std::ffi::c_void,
) -> i32 {
    let Some(json) = (unsafe { cstr(session_json) }) else {
        set_error("session_json is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    let Ok(session) = serde_json::from_str::<SessionJson>(json) else {
        set_error("session_json is not valid SessionJson");
        return AETHER_ERR_INVALID_ARG;
    };
    let Ok(id) = aether_api::EngineId::try_from(engine_id) else {
        set_error(format!("unknown engine id {engine_id}"));
        return AETHER_ERR_INVALID_ARG;
    };

    // register the C callback as the external forwarder, marshaled as
    // (kind_code, json envelope). user_data is passed as a raw address and
    // must outlive the session.
    let user_addr = user_data as usize;
    let forwarder: Option<aether_engine_manager::EventForwarder> = cb.map(|f| {
        let boxed: aether_engine_manager::EventForwarder = Box::new(move |event: aether_api::EngineEvent| {
            let kind = event.kind_code();
            let payload = serde_json::to_string(&event).unwrap_or_default();
            let envelope = serde_json::json!({
                "kind": event.kind(),
                "kind_code": kind,
                "payload": payload,
            });
            if let Ok(text) = CString::new(envelope.to_string()) {
                unsafe { f(kind, text.as_ptr(), user_addr as *mut std::ffi::c_void) };
            }
        });
        boxed
    });

    with_app!(app, a => {
        a.set_external_forwarder(forwarder);
        match a.session_start(id, &session.world_id, session.render_distance) {
            Ok(()) => AETHER_OK,
            Err(e) => {
                set_error(e.to_string());
                status_of(&e)
            }
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_session_pause(app: i64) -> i32 {
    with_app!(app, a => match a.pause() {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_session_resume(app: i64) -> i32 {
    with_app!(app, a => match a.resume() {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_session_stop(app: i64) -> i32 {
    with_app!(app, a => {
        let result = a.stop();
        let _ = a.set_external_forwarder(None);
        match result {
            Ok(()) => AETHER_OK,
            Err(e) => { set_error(e.to_string()); status_of(&e) }
        }
    })
}

// ----------------------------------------------------------------------
// Input
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_send_touch(
    app: i64,
    phase: i32,
    x: f32,
    y: f32,
    pointer: i64,
) -> i32 {
    let Ok(phase) = aether_api::TouchPhase::try_from(phase) else {
        set_error(format!("unknown touch phase {phase}"));
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.send_input(aether_api::InputEvent::Touch {
        phase,
        x,
        y,
        pointer: pointer as u64,
    }) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

/// SAFETY: `keycode` must be valid NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn aether_send_key(
    app: i64,
    keycode: *const c_char,
    pressed: i32,
) -> i32 {
    let Some(key) = (unsafe { cstr(keycode) }) else {
        set_error("keycode is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.send_input(aether_api::InputEvent::Key {
        keycode: key.to_owned(),
        pressed: pressed != 0,
    }) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_send_look(app: i64, dx: f32, dy: f32) -> i32 {
    with_app!(app, a => match a.send_input(aether_api::InputEvent::Look { dx, dy }) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_send_move(app: i64, x: f32, y: f32) -> i32 {
    with_app!(app, a => match a.send_input(aether_api::InputEvent::Move { x, y }) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

// ----------------------------------------------------------------------
// Performance
// ----------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AetherPerfSnapshot {
    pub fps: f64,
    pub frame_time_ms_avg: f64,
    pub one_percent_low_fps: f64,
    pub frame_time_ms_max: f64,
    pub rss_kb: u64,
    pub render_distance: u32,
    pub thermal_state: i32,
}

#[no_mangle]
pub unsafe extern "C" fn aether_perf_snapshot(
    app: i64,
    out: *mut AetherPerfSnapshot,
) -> i32 {
    if out.is_null() {
        set_error("out is null");
        return AETHER_ERR_INVALID_ARG;
    }
    with_app!(app, a => match a.perf_snapshot() {
        Some(snap) => {
            unsafe {
                *out = AetherPerfSnapshot {
                    fps: snap.fps,
                    frame_time_ms_avg: snap.frame_time_ms_avg,
                    one_percent_low_fps: snap.one_percent_low_fps,
                    frame_time_ms_max: snap.frame_time_ms_max,
                    rss_kb: snap.rss_kb.unwrap_or(0),
                    render_distance: snap.render_distance,
                    thermal_state: snap.thermal_state as i32,
                };
            }
            AETHER_OK
        }
        None => {
            set_error("no performance samples yet (start a session)");
            AETHER_ERR_BAD_STATE
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_poll_event(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => match a.poll_event() {
        Some(json) => unsafe { write_out(out, json) },
        None => AETHER_ERR_UNAVAILABLE,
    })
}

// ----------------------------------------------------------------------
// Worlds
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_list_worlds(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => { json_out(out, Ok(a.list_worlds())) })
}

/// SAFETY: `create_json` must be valid NUL-terminated UTF-8 JSON:
/// {"name":"My world","game_mode":"Survival","seed":1234}.
#[no_mangle]
pub unsafe extern "C" fn aether_create_world(
    app: i64,
    create_json: *const c_char,
    out: *mut *mut c_char,
) -> i32 {
    let Some(json) = (unsafe { cstr(create_json) }) else {
        set_error("create_json is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    let Ok(request) = serde_json::from_str::<CreateWorldRequest>(json) else {
        set_error("create_json is not a valid CreateWorldRequest");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => { json_out(out, a.create_world(&request)) })
}

/// SAFETY: `world_id` must be valid NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn aether_delete_world(app: i64, world_id: *const c_char) -> i32 {
    let Some(id) = (unsafe { cstr(world_id) }) else {
        set_error("world_id is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.delete_world(id) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_backup_world(app: i64, world_id: *const c_char) -> i32 {
    let Some(id) = (unsafe { cstr(world_id) }) else {
        set_error("world_id is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.backup_world(id) {
        Ok(_) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

// ----------------------------------------------------------------------
// Control profiles
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_list_control_profiles(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => { json_out(out, Ok(a.list_control_profiles())) })
}

#[no_mangle]
pub unsafe extern "C" fn aether_get_control_profile(
    app: i64,
    name: *const c_char,
    out: *mut *mut c_char,
) -> i32 {
    let Some(name) = (unsafe { cstr(name) }) else {
        set_error("name is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => { json_out(out, a.control_profile(name)) })
}

/// SAFETY: `profile_json` must be a valid ControlProfile JSON.
#[no_mangle]
pub unsafe extern "C" fn aether_save_control_profile(
    app: i64,
    profile_json: *const c_char,
) -> i32 {
    let Some(json) = (unsafe { cstr(profile_json) }) else {
        set_error("profile_json is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    let Ok(profile) = serde_json::from_str::<aether_controls::ControlProfile>(json) else {
        set_error("profile_json is not a valid ControlProfile");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.save_control_profile(profile) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

#[no_mangle]
pub unsafe extern "C" fn aether_reset_control_profile(
    app: i64,
    name: *const c_char,
) -> i32 {
    let Some(name) = (unsafe { cstr(name) }) else {
        set_error("name is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.reset_control_profile(name) {
        Ok(_) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

// ----------------------------------------------------------------------
// Settings
// ----------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn aether_get_settings(app: i64, out: *mut *mut c_char) -> i32 {
    with_app!(app, a => { json_out(out, Ok(a.settings().clone())) })
}

/// SAFETY: `settings_json` must be a valid Settings JSON.
#[no_mangle]
pub unsafe extern "C" fn aether_save_settings(app: i64, settings_json: *const c_char) -> i32 {
    let Some(json) = (unsafe { cstr(settings_json) }) else {
        set_error("settings_json is null or invalid UTF-8");
        return AETHER_ERR_INVALID_ARG;
    };
    let Ok(settings) = serde_json::from_str::<aether_settings::Settings>(json) else {
        set_error("settings_json is not a valid Settings object");
        return AETHER_ERR_INVALID_ARG;
    };
    with_app!(app, a => match a.save_settings(settings) {
        Ok(()) => AETHER_OK,
        Err(e) => { set_error(e.to_string()); status_of(&e) }
    })
}

// ----------------------------------------------------------------------
// Memory
// ----------------------------------------------------------------------

/// SAFETY: `s` must be a pointer returned by any of the out-params of
/// this ABI.
#[no_mangle]
pub unsafe extern "C" fn aether_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

// Re-exported for the JNI glue (feature android-jni).
#[cfg(feature = "android-jni")]
pub mod jni_glue;

// ----------------------------------------------------------------------
// Tests: exercise the C ABI directly from Rust, exactly as C would.
// ----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-ffi-tests-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    unsafe fn read_out(ptr: *mut c_char) -> String {
        let text = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
        unsafe { aether_free_string(ptr) };
        text
    }

    #[test]
    fn full_abi_round_trip() {
        unsafe {
            let root = temp_root("roundtrip");
            let root_c = CString::new(root.to_str().unwrap()).unwrap();
            let app = aether_app_create(root_c.as_ptr());
            assert!(app != 0, "app handle created");

            // version
            let mut out: *mut c_char = std::ptr::null_mut();
            assert_eq!(aether_version(&mut out), 0);
            let version = read_out(out);
            assert!(version.contains("aether-core"));

            // engine list: native adapter + loopback harness
            assert_eq!(aether_engine_list(app, &mut out), 0);
            let engines = read_out(out);
            assert!(engines.contains("\"id\":0"));
            assert!(engines.contains("\"id\":2"));

            // create world via JSON
            let create = CString::new(
                r#"{"name":"FFI World","game_mode":"Creative","seed":7}"#,
            )
            .unwrap();
            assert_eq!(aether_create_world(app, create.as_ptr(), &mut out), 0);
            let world = read_out(out);
            assert!(world.contains("\"name\":\"FFI World\""));

            // settings round trip
            assert_eq!(aether_get_settings(app, &mut out), 0);
            let settings_json = read_out(out);
            assert!(settings_json.contains("\"render_distance\":8"));
            let modified = settings_json.replace("\"render_distance\":8", "\"render_distance\":12");
            let save = CString::new(modified).unwrap();
            assert_eq!(aether_save_settings(app, save.as_ptr()), 0);

            // loopback session
            let session = CString::new(r#"{"world_id":"ffi-world","render_distance":8}"#)
                .unwrap();
            assert_eq!(
                aether_session_start(app, 2, session.as_ptr(), None, std::ptr::null_mut()),
                0
            );

            // input
            assert_eq!(aether_send_look(app, 0.5, -0.5), 0);
            assert_eq!(aether_send_move(app, 0.0, 1.0), 0);
            assert_eq!(aether_send_touch(app, 0, 0.5, 0.5, 1), 0);
            let key = CString::new("Space").unwrap();
            assert_eq!(aether_send_key(app, key.as_ptr(), 1), 0);

            std::thread::sleep(std::time::Duration::from_millis(200));

            // perf snapshot through the C struct
            let mut snap = std::mem::MaybeUninit::<AetherPerfSnapshot>::uninit();
            assert_eq!(aether_perf_snapshot(app, snap.as_mut_ptr()), 0);
            let snap = snap.assume_init();
            assert!(snap.fps > 30.0, "fps {}", snap.fps);
            assert_eq!(snap.render_distance, 8);

            // poll events
            let mut events = 0;
            while aether_poll_event(app, &mut out) == 0 {
                read_out(out);
                events += 1;
            }
            assert!(events > 0);

            // pause/resume/stop
            assert_eq!(aether_session_pause(app), 0);
            assert_eq!(aether_session_resume(app), 0);
            assert_eq!(aether_session_stop(app), 0);

            // backup
            let world_id = CString::new("ffi-world").unwrap();
            assert_eq!(aether_backup_world(app, world_id.as_ptr()), 0);

            aether_app_destroy(app);
        }
    }

    #[test]
    fn native_engine_is_honestly_unavailable_over_ffi() {
        unsafe {
            let root = temp_root("native-unavailable");
            let root_c = CString::new(root.to_str().unwrap()).unwrap();
            let app = aether_app_create(root_c.as_ptr());
            // create the world first
            let create = CString::new(r#"{"name":"W","game_mode":"Survival"}"#).unwrap();
            let mut out: *mut c_char = std::ptr::null_mut();
            assert_eq!(aether_create_world(app, create.as_ptr(), &mut out), 0);
            read_out(out);

            let session = CString::new(r#"{"world_id":"w"}"#).unwrap();
            let status = aether_session_start(app, 0, session.as_ptr(), None, std::ptr::null_mut());
            assert_eq!(status, 3, "AETHER_ERR_UNAVAILABLE for the native adapter");

            // the last error explains exactly why
            let mut msg: *mut c_char = std::ptr::null_mut();
            assert_eq!(aether_last_error(&mut msg), 0);
            let text = read_out(msg);
            assert!(
                text.contains("Horizon upstream not vendored"),
                "error message: {text}"
            );

            aether_app_destroy(app);
        }
    }

    #[test]
    fn invalid_arguments_return_typed_errors() {
        unsafe {
            let root = temp_root("invalid");
            let root_c = CString::new(root.to_str().unwrap()).unwrap();
            let app = aether_app_create(root_c.as_ptr());

            // null root -> 0 handle
            assert_eq!(aether_app_create(std::ptr::null()), 0);

            // null world id
            assert_eq!(
                aether_backup_world(app, std::ptr::null()),
                AETHER_ERR_INVALID_ARG
            );

            // garbage JSON session
            let bad = CString::new("not json").unwrap();
            let mut out: *mut c_char = std::ptr::null_mut();
            assert_eq!(
                aether_session_start(app, 2, bad.as_ptr(), None, std::ptr::null_mut()),
                AETHER_ERR_INVALID_ARG
            );

            // unknown engine id
            let session = CString::new(r#"{"world_id":"w"}"#).unwrap();
            assert_eq!(
                aether_session_start(app, 99, session.as_ptr(), None, std::ptr::null_mut()),
                AETHER_ERR_INVALID_ARG
            );
            let _ = out;

            aether_app_destroy(app);
        }
    }
}
