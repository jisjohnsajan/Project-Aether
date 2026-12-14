//! Live test: the Java engine hosting the REAL, unmodified Minecraft 1.20.1
//! client through the session system, in-process.
//!
//! Child-process harness (the jvm-host live tests host and return; the
//! Minecraft client, however, calls `System.exit` on failure paths, which
//! terminates the whole hosting process — the JNI rule, and on Android
//! exactly the app-process model). So the test runs the engine in a child
//! process (a re-invocation of this test binary) and asserts on the child's
//! markers and exit behavior:
//!
//! * `AETHER-JAVA: JVM-CREATED`  — JNI_CreateJavaVM succeeded in-process.
//! * `AETHER-JAVA: MAIN-INVOKED` — the original `net.minecraft.client.main.Main`
//!   was invoked with metadata-derived arguments.
//! * A JVM failure marker or a nonzero exit is the *expected* outcome on a
//!   headless host (GLFW window creation) — the game's own crash diagnostics
//!   proving it got as far as graphics initialization.
//!
//! Requirements: AETHER_LIVE=1, a prepared Minecraft 1.20.1
//! (`aether prepare 1.20.1`), and a JVM on the host (JAVA_HOME or
//! AETHER_LIBJVM). Skips cleanly otherwise.
//!
//! AETHER_JAVA_ENGINE_CHILD=1 in the child selects the child role.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use aether_api::{
    EngineConfig, EngineEvent, EngineStatus, GameEngine, GameSession,
};
use aether_foundation::AetherPaths;

fn data_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../aether-data")
}

fn prepared_1201(paths: &AetherPaths) -> bool {
    paths.version_jar("1.20.1").is_file() && paths.version_json("1.20.1").is_file()
}

fn jvm_available() -> bool {
    std::env::var(aether_java_engine::ENV_LIBJVM).is_ok()
        || jvm_host::inproc::locate_libjvm().is_some()
}

/// The child role: host the game and exit with the engine's own outcome.
/// Markers on stdout are the parent's assertions.
#[test]
fn java_engine_child_launcher() {
    if std::env::var("AETHER_JAVA_ENGINE_CHILD").as_deref() != Ok("1") {
        return; // parent run: the wrapper test below spawns us with the env set
    }
    let root = data_root();
    let mut engine = aether_java_engine::JavaEngine::new(root).with_version("1.20.1");
    let events: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&events);
    engine.set_event_handler(Box::new(move |ev: EngineEvent| {
        if let Ok(mut v) = sink.lock() {
            v.push(match ev {
                EngineEvent::State { status } => format!("state:{}", status.key()),
                EngineEvent::Log { message, .. } => format!("log:{message}"),
                EngineEvent::Error { message } => format!("error:{message}"),
                EngineEvent::Exit { reason } => format!("exit:{reason}"),
                EngineEvent::Frame { .. } => "frame".to_string(),
                EngineEvent::WorldSaved { .. } => "world_saved".to_string(),
            });
        }
    }));
    engine
        .initialize(EngineConfig::default())
        .expect("child: initialize");
    let result = engine.start_session(GameSession {
        world_id: "aether-m2-poc".into(),
        world_name: "Aether M2 PoC".into(),
        mode: Default::default(),
        render_distance: 8,
        account: None,
    });
    match result {
        Ok(()) => {
            // Block until the engine thread reaches a terminal state
            // (Stopped/Failed) — tolerate the thread not having flipped the
            // status to Running yet when we first look.
            let deadline = std::time::Instant::now() + Duration::from_secs(300);
            loop {
                let st = engine.status();
                let done = matches!(st, EngineStatus::Stopped | EngineStatus::Failed(_));
                if done {
                    break;
                }
                if std::time::Instant::now() > deadline {
                    println!("AETHER-JAVA: CHILD-TIMEOUT after 300s");
                    std::process::exit(75);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            if let Ok(v) = events.lock() {
                for e in v.iter() {
                    println!("AETHER-EVENT: {e}");
                }
            }
            let st = engine.status();
            println!("AETHER-JAVA: SESSION-DONE status={}", st.key());
            let failed = matches!(st, EngineStatus::Failed(_));
            std::process::exit(if failed { 1 } else { 0 });
        }
        Err(e) => {
            println!("AETHER-JAVA: START-FAILED {e}");
            std::process::exit(2);
        }
    }
}

/// The parent role: spawn the child (this binary, child env), capture
/// markers, assert the genuine-JVM evidence.
#[test]
fn java_engine_hosts_real_minecraft_1_20_1() {
    if std::env::var("AETHER_JAVA_ENGINE_CHILD").as_deref() == Ok("1") {
        return; // child role handled above
    }
    if std::env::var("AETHER_LIVE").as_deref() != Ok("1") {
        eprintln!("SKIP java_engine_hosts_real_minecraft_1_20_1: set AETHER_LIVE=1");
        return;
    }
    let paths = AetherPaths::new(data_root());
    if !prepared_1201(&paths) {
        eprintln!(
            "SKIP java_engine_hosts_real_minecraft_1_20_1: 1.20.1 not prepared under {} — run `aether prepare 1.20.1`",
            data_root().display()
        );
        return;
    }
    if !jvm_available() {
        eprintln!("SKIP java_engine_hosts_real_minecraft_1_20_1: no JVM on host");
        return;
    }

    let exe = std::env::current_exe().expect("current_exe");
    let out = Command::new(&exe)
        .env("AETHER_JAVA_ENGINE_CHILD", "1")
        .arg("--exact")
        .arg("java_engine_child_launcher")
        .arg("--nocapture")
        .output()
        .expect("spawn child engine process");

    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    println!("--- child stdout ---\n{stdout}");
    println!("--- child stderr (tail) ---\n{}", tail(&stderr, 20));
    println!("--- child exit: {:?} ---", out.status.code());

    assert!(
        stdout.contains("AETHER-JAVA: JVM-CREATED"),
        "engine must host a real JVM in-process (markers: {stdout})"
    );
    assert!(
        stdout.contains("AETHER-JAVA: MAIN-INVOKED net.minecraft.client.main.Main"),
        "the original Main class must be invoked (markers: {stdout})"
    );
    // Evidence that classes of the real game loaded: the game's own log or
    // its own crash report (the headless GLFW failure happens in the Render
    // thread; either artifact proves the real client booted far enough to
    // write its own files).
    let instance = data_root().join("instances/1.20.1");
    let game_log = instance.join("logs/latest.log");
    let crash_dir = instance.join("crash-reports");
    let mut evidence_ok = false;
    if let Ok(text) = std::fs::read_to_string(&game_log) {
        if text.contains("Minecraft") && (text.contains("Setting user") || text.contains("Backend library: LWJGL")) {
            evidence_ok = true;
        }
    }
    let mut crash_file: Option<PathBuf> = None;
    if !evidence_ok {
        if let Ok(entries) = std::fs::read_dir(&crash_dir) {
            let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            files.sort();
            if let Some(last) = files.last() {
                if let Ok(text) = std::fs::read_to_string(last) {
                    if text.contains("Minecraft Version: 1.20.1")
                        && text.contains("Failed to initialize GLFW")
                    {
                        crash_file = Some(last.clone());
                        evidence_ok = true;
                    }
                }
            }
        }
    }
    assert!(
        evidence_ok,
        "the real game must have written its own log or crash report under {} (child stdout: {stdout})",
        instance.display()
    );
    if let Some(cf) = crash_file {
        println!("evidence artifact: {}", cf.display());
    }
    // Headless host: the game must FAIL at graphics init (GLFW) — that is the
    // documented boundary, not a regression. A *successful* exit on headless
    // would be suspicious.
    let status = out.status.code().unwrap_or(-1);
    assert!(
        stdout.contains("SESSION-DONE status=failed")
            || stdout.contains("START-FAILED")
            || status != 0,
        "on a headless host the game must stop at graphics init (got exit {status}, stdout tail: {})",
        tail(&stdout, 8)
    );
}

fn tail(s: &str, n: usize) -> String {
    let lines: Vec<&str> = s.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}
