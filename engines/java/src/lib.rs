//! # aether-java-engine
//!
//! The `EngineId::Java` implementation of the [`GameEngine`] contract: the
//! bridge between the application session system and the **genuine in-process
//! JVM launch chain** built in sessions 2–3.
//!
//! What this engine does on `start_session` (the Android hosting model,
//! implemented once and verified on desktop):
//!
//! 1. Load the version metadata for the target Minecraft version —
//!    **offline-first**: the side-loaded detail JSON (as the Android runbook
//!    installs via adb) is used as-is; the Mojang manifest is only fetched
//!    when the version is not present locally (desktop/CI convenience).
//! 2. Resolve libraries the metadata declares, build the real classpath and
//!    locate the natives directory exactly like the verified CLI chain
//!    (`aether prepare` / `aether launch`).
//! 3. `dlopen` a JVM library — `AETHER_LIBJVM` (the Android app passes its
//!    bundled mobile-OpenJDK path) or desktop discovery — and create the
//!    JVM **inside this process** (`JNI_CreateJavaVM`) with the full
//!    launcher-generated option set: `-cp <classpath>`,
//!    `-Djava.library.path=<natives>`, `-Xmx…` plus every metadata JVM rule
//!    (`build_jvm_args`).
//! 4. Invoke `net.minecraft.client.main.Main.main(String[])` — the original,
//!    unmodified entry point — on a dedicated engine thread.
//! 5. Report lifecycle events (`State`, `Log`, `Error`, `Exit`) through the
//!    engine-manager event pipeline (the FFI poll channel on mobile).
//!
//! ## Honest scope notes (M2)
//!
//! * **No framebuffer yet.** On a headless host the game reaches GLFW window
//!   creation and exits; on Android the surface/GL bridge (gl4es + the GLFW
//!   callback shim) is the remaining M2/M3 work. The engine does not fake
//!   rendering evidence.
//! * **Input is accepted and queued**, not yet forwarded: the semantic events
//!   land in a bounded queue whose consumer is the GLFW callback bridge
//!   (M3). The queue is inspectable for diagnostics.
//! * **pause/resume** are typed `Unsupported` until the callback bridge
//!   exists — reported, never silently ignored.
//! * One JVM per process (JNI rule): a second session start in the same
//!   process is an explicit `AlreadyRunning` error, never a silent re-create.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use aether_api::{
    EngineCapabilities, EngineConfig, EngineError, EngineEvent, EngineId, EngineInfo, EngineStatus,
    EventHandler, GameEngine, GameSession, InputEvent, RenderingBackend,
};
use aether_foundation::{AetherConfig, AetherPaths, Platform};
use game_launcher::{build_game_args, build_jvm_args, LaunchContext};
use jvm_host::inproc::{locate_libjvm, InProcessJvm};
use library_manager::{build_classpath, resolve};
use metadata::VersionDetail;
use runtime_manager::JvmOptions;

/// Environment variable the Android app uses to point the engine at the
/// bundled mobile-OpenJDK `libjvm.so` (extracted from APK assets).
pub const ENV_LIBJVM: &str = "AETHER_LIBJVM";

/// Environment variable selecting the Minecraft version to launch
/// (default: `1.20.1`, the M2 PoC target).
pub const ENV_MC_VERSION: &str = "AETHER_MC_VERSION";

/// Environment variable for the JVM heap in MiB (default: 1024 desktop;
/// the low-end-device budget rules apply on Android — see docs/performance).
pub const ENV_JAVA_HEAP_MB: &str = "AETHER_JAVA_HEAP_MB";

/// Cap of the pending input queue (diagnostics-visible).
const INPUT_QUEUE_CAP: usize = 256;

// ---------------------------------------------------------------------------
// Launch specification (built before the thread starts; errors are typed)
// ---------------------------------------------------------------------------

/// Everything the engine thread needs to host and drive the game — built and
/// validated synchronously in `start_session` so that every failure
/// (missing file, missing runtime, bad metadata) is a typed `EngineError`
/// with an exact remedy, not a thread panic.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub version_id: String,
    pub libjvm: PathBuf,
    pub jvm_args: Vec<String>,
    pub main_class: String,
    pub game_args: Vec<String>,
    pub game_dir: PathBuf,
}

/// Build the launch specification for `version_id` under `paths`.
///
/// Offline-first: uses the side-loaded version JSON when present; fetches the
/// manifest (network) only when the version is not installed yet.
pub fn build_spec(paths: &AetherPaths, version_id: &str) -> Result<LaunchSpec, EngineError> {
    let cfg = AetherConfig::load(paths);
    let platform = Platform::current();

    // 1. Version detail: local file first (Android side-load / CLI prepare).
    let detail: VersionDetail = if paths.version_json(version_id).exists() {
        VersionDetail::load_file(&paths.version_json(version_id)).map_err(|e| {
            EngineError::SessionFailed(format!(
                "installed version {version_id} has unreadable metadata ({}): {e}",
                paths.version_json(version_id).display()
            ))
        })?
    } else {
        #[cfg(feature = "http")]
        {
            // Host-side convenience only (feature `http`): manifest -> detail.
            // Mobile builds compile without a TLS stack by design — files
            // are side-loaded per docs/android-runbook.md.
            let manifest =
                metadata::VersionManifest::fetch(&cfg.manifest_url, cfg.http_timeout_secs)
                    .map_err(|e| {
                        EngineError::SessionFailed(format!(
                            "version {version_id} not installed and Mojang manifest unreachable: {e}"
                        ))
                    })?;
            let entry = manifest.find(version_id).ok_or_else(|| {
                EngineError::SessionFailed(format!(
                    "Mojang manifest does not list {version_id}"
                ))
            })?;
            let d = VersionDetail::fetch(&entry.url, cfg.http_timeout_secs).map_err(
                |e| EngineError::SessionFailed(format!("version detail fetch failed: {e}")),
            )?;
            d.save_file(&paths.version_json(version_id))
                .map_err(|e| EngineError::Internal(format!("cannot cache version json: {e}")))?;
            d
        }
        #[cfg(not(feature = "http"))]
        {
            return Err(EngineError::SessionFailed(format!(
                "version {version_id} is not installed locally ({} missing) — on host builds enable \
                 the `http` feature or run `aether prepare {version_id}`; on Android side-load the \
                 version per docs/android-runbook.md",
                paths.version_json(version_id).display()
            )));
        }
    };

    // 2. Classpath + natives from the metadata (verified install layout).
    let client_jar = paths.version_jar(version_id);
    if !client_jar.exists() {
        return Err(EngineError::SessionFailed(format!(
            "client jar missing: {} — run `aether prepare {version_id}` or side-load it (docs/android-runbook.md)",
            client_jar.display()
        )));
    }
    let resolved = resolve(&detail, &platform, &cfg.libraries_fallback_url);
    let classpath = build_classpath(paths, &resolved, &client_jar);
    // Natives policy (honest, generation-aware): LWJGL 3.2.3+ (MC 1.17+)
    // extracts its natives FROM THE CLASSPATH JARS at runtime — an empty
    // natives dir is normal for those versions (1.20.1 ships 7 such jars).
    // Older versions (<= 1.16.5) need the extracted natives dir. The typed
    // error fires only when NEITHER route exists.
    let natives_dir = paths.natives_dir(version_id);
    let natives_present = std::fs::read_dir(&natives_dir).map(|m| m.count() > 0).unwrap_or(false);
    let classpath_has_native_jars = classpath.contains("-natives-");
    if !natives_present && !classpath_has_native_jars {
        return Err(EngineError::SessionFailed(format!(
            "no LWJGL natives available: neither an extracted natives dir ({}) nor a natives jar \
             on the classpath — run `aether prepare {version_id}` or side-load it",
            natives_dir.display()
        )));
    }

    // 3. JVM library resolution, in order:
    //    a. `AETHER_LIBJVM` explicit override (tests, CI, host debugging);
    //    b. a runtime installed under `<root>/runtimes/<abi-dir>/` — the
    //       Android path: the app extracts the bundled JRE from APK assets
    //       to filesDir/runtimes/<abi-dir>/ (Kotlin cannot set process env
    //       vars, so the engine discovers it here);
    //    c. host discovery (JAVA_HOME / /usr/lib/jvm).
    //    A version-specific preference is honored when the metadata states
    //    its Java requirement (MC 1.20.1 -> major 17).
    let explicit = std::env::var(ENV_LIBJVM).ok().filter(|p| !p.is_empty());
    let libjvm = match explicit {
        Some(p) => {
            let p = PathBuf::from(p);
            if !p.is_file() {
                return Err(EngineError::Unavailable(format!(
                    "{ENV_LIBJVM} points at a missing file: {}",
                    p.display()
                )));
            }
            p
        }
        None => {
            let want_major = detail.java_requirement_raw().map(|(_, m)| m);
            match discover_bundled_runtime(&paths, want_major) {
                Some(p) => p,
                None => locate_libjvm().ok_or_else(|| {
                    EngineError::Unavailable(format!(
                        "no JVM library found: set {ENV_LIBJVM} (Android: bundled mobile OpenJDK) or install a JRE/JDK"
                    ))
                })?,
            }
        }
    };

    // 4. Launcher-generated argument sets (both metadata generations).
    let ctx = LaunchContext::offline(paths, &detail, classpath);
    let heap_mb = std::env::var(ENV_JAVA_HEAP_MB)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .or_else(default_heap_mb)
        .unwrap_or(1024);
    let jvm_opts = JvmOptions { heap_mb: Some(heap_mb), ..Default::default() };
    let mut jvm_args = build_jvm_args(&detail, &ctx, &platform, &jvm_opts);
    // JNI-created VMs consume JavaVMOption strings; `-cp` is a *launcher
    // executable* concept and is silently DROPPED by JNI_CreateJavaVM (our
    // ignoreUnrecognized=1), which surfaced as NoClassDefFoundError for the
    // main class in the live session-4 test. Convert it to the property the
    // JVM itself honors:
    if let Some(pos) = jvm_args.iter().position(|a| a == "-cp" || a == "-classpath") {
        if let Some(cp) = jvm_args.get(pos + 1).cloned() {
            jvm_args.splice(pos..pos + 2, [format!("-Djava.class.path={cp}")]);
        }
    }
    let game_args = build_game_args(&detail, &ctx, &platform);

    Ok(LaunchSpec {
        version_id: version_id.to_string(),
        libjvm,
        jvm_args,
        main_class: detail.main_class().to_string(),
        game_args,
        game_dir: ctx.game_dir.clone(),
    })
}

/// Default heap: 1024 MB. The real mobile budget (1.5 GB on 3 GB-class
/// devices, up to ~2.5 GB on 6 GB+ — docs/performance tier table) is set
/// per device tier by the platform layer via `AETHER_JAVA_HEAP_MB`; this
/// default keeps host runs modest.
fn default_heap_mb() -> Option<u32> {
    Some(1024)
}

/// Find a mobile-OpenJDK runtime installed under `<root>/runtimes/*/`
/// (layout: `runtimes/<abi-dir>/lib/server/libjvm.so` + a `release` file).
/// When the version's Java requirement is known, prefer an exact major
/// match; otherwise the first usable runtime wins.
///
/// The Android app extracts the bundled JRE (APK asset) to this layout at
/// first run — see runtimes/openjdk-mobile/MANIFEST.md and the runbook.
fn discover_bundled_runtime(paths: &AetherPaths, want_major: Option<u32>) -> Option<PathBuf> {
    let runtimes_dir = paths.runtimes();
    let entries = std::fs::read_dir(&runtimes_dir).ok()?;
    let mut candidates: Vec<(Option<u32>, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let home = entry.path();
        let release = home.join("release");
        let libjvm = home.join("lib/server/libjvm.so");
        if !libjvm.is_file() {
            continue;
        }
        // The `release` file states JAVA_VERSION="<major>..."; Pojav and
        // Termux layouts both carry it (runtime-manager probes the same).
        let major = std::fs::read_to_string(&release)
            .ok()
            .and_then(|text| {
                text.lines().find_map(|l| {
                    l.strip_prefix("JAVA_VERSION=\"")?.split(['.', '"']).next()?.parse::<u32>().ok()
                })
            });
        candidates.push((major, libjvm));
    }
    // Exact-major preference, then any candidate.
    candidates
        .iter()
        .find(|(m, _)| *m == want_major)
        .or_else(|| candidates.first())
        .map(|(_, p)| p.clone())
}

// ---------------------------------------------------------------------------
// Shared state between the engine handle and the engine thread
// ---------------------------------------------------------------------------

struct Shared {
    status: EngineStatus,
    /// Pending semantic input events, waiting for the GLFW callback bridge.
    input_queue: VecDeque<InputEvent>,
}

fn emit(handler: &Arc<Mutex<Option<EventHandler>>>, event: EngineEvent) {
    if let Ok(mut guard) = handler.lock() {
        if let Some(h) = guard.as_mut() {
            h(event);
        }
    }
}

// ---------------------------------------------------------------------------
// The engine
// ---------------------------------------------------------------------------

/// The Java engine: hosts the original Minecraft client through a genuine
/// in-process JVM. One instance per application; one JVM per process.
pub struct JavaEngine {
    shared: Arc<Mutex<Shared>>,
    handler: Arc<Mutex<Option<EventHandler>>>,
    thread: Option<JoinHandle<()>>,
    root: PathBuf,
    version_id: String,
    config: Option<EngineConfig>,
}

impl JavaEngine {
    /// Create the engine bound to the application data root (the same root
    /// `aether_app_create` opened) and the Minecraft version to launch
    /// (`AETHER_MC_VERSION` or `1.20.1`).
    pub fn new(root: impl Into<PathBuf>) -> JavaEngine {
        let version_id = std::env::var(ENV_MC_VERSION).unwrap_or_else(|_| "1.20.1".to_string());
        JavaEngine {
            shared: Arc::new(Mutex::new(Shared {
                status: EngineStatus::Uninitialized,
                input_queue: VecDeque::new(),
            })),
            handler: Arc::new(Mutex::new(None)),
            thread: None,
            root: root.into(),
            version_id,
            config: None,
        }
    }

    /// Override the Minecraft version this engine launches.
    pub fn with_version(mut self, version_id: impl Into<String>) -> Self {
        self.version_id = version_id.into();
        self
    }

    /// The pending input events (diagnostics; the M3 GLFW bridge consumes it).
    pub fn pending_input(&self) -> Vec<InputEvent> {
        self.shared
            .lock()
            .map(|s| s.input_queue.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn set_status(&self, status: EngineStatus) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.status = status;
        }
    }
}

impl GameEngine for JavaEngine {
    fn engine_info(&self) -> EngineInfo {
        EngineInfo {
            id: EngineId::Java,
            name: "Java Edition (in-process JVM)".to_string(),
            version: concat!("aether-java-engine ", env!("CARGO_PKG_VERSION")).to_string(),
            capabilities: EngineCapabilities {
                // Desktop GL is translated by the gl4es compatibility layer
                // onto GLES (M2 bundling). Vulkan (LTW path) is reported the
                // day it is bundled and verified — not before.
                rendering_backends: vec![RenderingBackend::GlEs3],
                max_render_distance: 32,
                supports_simulation_distance: true,
                supports_resource_packs: true,
                supports_native_mods: false,
                supports_java_mods: true,
                supports_offline_singleplayer: true,
                min_memory_mb: 3072,
            },
        }
    }

    fn initialize(&mut self, config: EngineConfig) -> Result<(), EngineError> {
        config.validate()?;
        // A JVM library must be locatable at initialize time (not start time)
        // so the compatibility verdict surfaces before a session is offered:
        // explicit env override, a bundled runtime under the app data root
        // (the Android path), or host discovery.
        let explicit = std::env::var(ENV_LIBJVM).ok().filter(|p| !p.is_empty());
        let bundled = discover_bundled_runtime(&AetherPaths::new(self.root.clone()), None);
        if explicit.is_none() && bundled.is_none() && locate_libjvm().is_none() {
            return Err(EngineError::Unavailable(format!(
                "no JVM library found for the Java engine: set {ENV_LIBJVM} to the bundled mobile OpenJDK libjvm.so (Android) or install a JRE/JDK (host)"
            )));
        }
        self.config = Some(config);
        self.set_status(EngineStatus::Initialized);
        Ok(())
    }

    fn start_session(&mut self, session: GameSession) -> Result<(), EngineError> {
        if let Some(t) = self.thread.take() {
            if !t.is_finished() {
                self.thread = Some(t);
                return Err(EngineError::AlreadyRunning(format!(
                    "a JVM is already hosted in this process (JNI allows one per process); version {}",
                    self.version_id
                )));
            }
        }
        let _config = self.config.as_ref().ok_or(EngineError::NotInitialized)?;

        // Build the spec synchronously: every failure is a typed error with
        // an exact remedy (files, runtime, metadata) — never a thread panic.
        let paths = AetherPaths::new(self.root.clone());
        let spec = build_spec(&paths, &self.version_id)?;
        std::fs::create_dir_all(&spec.game_dir).map_err(|e| {
            EngineError::Internal(format!(
                "cannot create game dir {}: {e}",
                spec.game_dir.display()
            ))
        })?;

        // Engine thread: host the JVM, invoke the original main, report.
        let shared = Arc::clone(&self.shared);
        let handler = Arc::clone(&self.handler);
        let session_world = session.world_id.clone();
        emit(
            &handler,
            EngineEvent::Log {
                level: "info".into(),
                message: format!(
                    "java-engine: hosting {} ({}), main {}",
                    spec.version_id,
                    spec.libjvm.display(),
                    spec.main_class
                ),
            },
        );

        let thread = std::thread::Builder::new()
            .name("aether-java-engine".into())
            .spawn(move || {
                if let Ok(mut s) = shared.lock() {
                    s.status = EngineStatus::Running;
                }
                emit(&handler, EngineEvent::State { status: EngineStatus::Running });

                let outcome = run_session(&spec, &shared, &handler, &session_world);

                if let Ok(mut s) = shared.lock() {
                    s.status = match &outcome {
                        Ok(reason) => {
                            emit(&handler, EngineEvent::Exit { reason: reason.clone() });
                            EngineStatus::Stopped
                        }
                        Err(msg) => {
                            emit(&handler, EngineEvent::Error { message: msg.clone() });
                            emit(&handler, EngineEvent::Exit { reason: format!("failed: {msg}") });
                            EngineStatus::Failed(msg.clone())
                        }
                    };
                }
                if let Ok(s) = shared.lock() {
                    emit(&handler, EngineEvent::State { status: s.status.clone() });
                }
            })
            .map_err(|e| EngineError::Internal(format!("cannot spawn engine thread: {e}")))?;

        self.thread = Some(thread);
        Ok(())
    }

    fn send_input(&mut self, event: InputEvent) -> Result<(), EngineError> {
        let mut shared = self.shared.lock().map_err(|_| {
            EngineError::Internal("java-engine state poisoned".into())
        })?;
        match shared.status {
            EngineStatus::Running | EngineStatus::Paused => {
                if shared.input_queue.len() >= INPUT_QUEUE_CAP {
                    shared.input_queue.pop_front(); // bounded, oldest dropped
                }
                shared.input_queue.push_back(event);
                Ok(())
            }
            _ => Err(EngineError::NotRunning),
        }
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        Err(EngineError::Unsupported(
            "pausing the hosted JVM requires the GLFW callback bridge (M3); reported, not silently ignored".into(),
        ))
    }

    fn resume(&mut self) -> Result<(), EngineError> {
        Err(EngineError::Unsupported(
            "resuming the hosted JVM requires the GLFW callback bridge (M3); reported, not silently ignored".into(),
        ))
    }

    fn shutdown(&mut self) -> Result<(), EngineError> {
        let running = self.thread.as_ref().map(|t| !t.is_finished()).unwrap_or(false);
        if running {
            return Err(EngineError::Unsupported(
                "the hosted JVM cannot be force-stopped in-process (DestroyJavaVM waits for main to return); Android kills the app process instead — documented in ADR-012".into(),
            ));
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.set_status(EngineStatus::Stopped);
        Ok(())
    }

    fn status(&self) -> EngineStatus {
        self.shared
            .lock()
            .map(|s| s.status.clone())
            .unwrap_or(EngineStatus::Uninitialized)
    }

    fn set_event_handler(&mut self, handler: EventHandler) {
        if let Ok(mut guard) = self.handler.lock() {
            *guard = Some(handler);
        }
    }
}

/// Host the JVM and run the original main class; returns the exit reason or
/// a precise error. `System.exit` inside the JVM terminates the whole
/// process (JNI rule) — which on Android is the app process, i.e. exactly the
/// PojavLauncher model. The engine thread itself must never panic on these
/// paths: a panic inside a process hosting a JVM takes the app with it.
fn run_session(
    spec: &LaunchSpec,
    shared: &Arc<Mutex<Shared>>,
    handler: &Arc<Mutex<Option<EventHandler>>>,
    world: &str,
) -> Result<String, String> {
    let jvm = match InProcessJvm::create(&spec.libjvm, &spec.jvm_args) {
        Ok(j) => j,
        Err(e) => return Err(format!("JNI_CreateJavaVM failed: {e}")),
    };
    let java_version = jvm.system_property("java.version").unwrap_or_default();
    emit(
        handler,
        EngineEvent::Log {
            level: "info".into(),
            message: format!(
                "java-engine: JVM hosted in-process (java.version={java_version}); invoking {} for world '{world}'",
                spec.main_class
            ),
        },
    );

    // Marker lines for harnesses: the moment the original main is invoked.
    println!(
        "AETHER-JAVA: JVM-CREATED java.version={java_version} class={} world={world}",
        spec.main_class
    );
    println!("AETHER-JAVA: MAIN-INVOKED {}", spec.main_class);

    let main_result = jvm.run_main(&spec.main_class, &spec.game_args);
    match main_result {
        Ok(()) => {
            // main returned normally (unusual for the MC client, which exits
            // via System.exit on shutdown paths — that terminates us first).
            let _ = jvm.destroy();
            Ok(format!(
                "main returned normally ({}); world session for '{world}' ended",
                spec.main_class
            ))
        }
        Err(e) => {
            // Surface the real Java cause (stack trace on stderr) before
            // cleaning up — the JNI layer alone only says "exception thrown".
            jvm.describe_pending_exception();
            // Exception in main, or the JNI call failed after an in-JVM
            // System.exit was issued mid-flight. Clean up what we can.
            let _ = jvm.destroy();
            Err(format!(
                "main {} threw or failed: {e} (on a headless host this is the expected GLFW-init boundary; see docs/M0/GRAPHICS_COMPATIBILITY.md)",
                spec.main_class
            ))
        }
    }
    .map(|r| {
        // Final input-queue diagnostic: what the M3 bridge would have consumed.
        if let Ok(s) = shared.lock() {
            if !s.input_queue.is_empty() {
                emit(
                    handler,
                    EngineEvent::Log {
                        level: "info".into(),
                        message: format!(
                            "java-engine: {} input event(s) remained queued (awaiting the GLFW callback bridge, M3)",
                            s.input_queue.len()
                        ),
                    },
                );
            }
        }
        r
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_at(root: &std::path::Path) -> JavaEngine {
        JavaEngine::new(root.to_path_buf())
    }

    #[test]
    fn engine_info_is_the_java_engine_wire_shape() {
        let e = engine_at(std::path::Path::new("/tmp/x"));
        let info = e.engine_info();
        assert_eq!(info.id, EngineId::Java);
        assert!(info.capabilities.supports_java_mods);
        assert_eq!(info.capabilities.max_render_distance, 32);
        assert_eq!(info.capabilities.min_memory_mb, 3072);
        // Only backends actually bundled today are claimed:
        assert_eq!(info.capabilities.rendering_backends, vec![RenderingBackend::GlEs3]);
    }

    #[test]
    fn initialize_requires_a_locatable_jvm() {
        let dir = std::env::temp_dir().join("aether-java-engine-init");
        std::fs::create_dir_all(&dir).unwrap();
        let saved = std::env::var(ENV_LIBJVM).ok();
        std::env::remove_var(ENV_LIBJVM);
        let mut e = engine_at(&dir);
        let no_jdk = locate_libjvm().is_none();
        let result = e.initialize(EngineConfig::default());
        if let Some(v) = saved {
            std::env::set_var(ENV_LIBJVM, v);
        }
        if no_jdk {
            assert!(matches!(result, Err(EngineError::Unavailable(_))));
        } else {
            result.expect("initialize with a locatable JVM must succeed");
            assert_eq!(e.status(), EngineStatus::Initialized);
        }
    }

    #[test]
    fn start_session_without_files_is_a_typed_error() {
        let dir = std::env::temp_dir().join("aether-java-engine-empty");
        std::fs::create_dir_all(&dir).unwrap();
        let mut e = engine_at(&dir).with_version("1.20.1-no-such-version");
        e.initialize(EngineConfig::default()).ok(); // JDK present on CI host
        let err = e.start_session(GameSession {
            world_id: "w".into(),
            world_name: "W".into(),
            mode: Default::default(),
            render_distance: 8,
            account: None,
        });
        match err {
            Err(EngineError::SessionFailed(msg)) => {
                assert!(
                    msg.contains("not installed")
                        || msg.contains("missing")
                        || msg.contains("does not list"),
                    "error must state the exact missing artifact: {msg}"
                );
            }
            other => panic!("expected SessionFailed, got {other:?}"),
        }
    }

    #[test]
    fn input_is_rejected_when_not_running() {
        use aether_api::InputEvent;
        let dir = std::env::temp_dir().join("aether-java-engine-input");
        std::fs::create_dir_all(&dir).unwrap();
        let mut e = engine_at(&dir);
        let res = e.send_input(InputEvent::Key { keycode: "KeyW".into(), pressed: true });
        assert!(matches!(res, Err(EngineError::NotRunning)));
        assert!(e.pending_input().is_empty());
    }

    #[test]
    fn pause_and_resume_report_unsupported_honestly() {
        let dir = std::env::temp_dir().join("aether-java-engine-pause");
        std::fs::create_dir_all(&dir).unwrap();
        let mut e = engine_at(&dir);
        assert!(matches!(e.pause(), Err(EngineError::Unsupported(_))));
        assert!(matches!(e.resume(), Err(EngineError::Unsupported(_))));
    }
}
