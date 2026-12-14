//! # aether-integration-tests
//!
//! End-to-end tests of the whole application shell (MTS-001 section 13,
//! "Integration testing"): storage layout, settings persistence, world
//! lifecycle with backups, control profile validation, engine selection
//! rules, session lifecycle with input routing and event delivery,
//! performance telemetry — plus the JVM research gate tool.

use aether_api::{EngineId, EngineStatus, InputEvent};
use aether_core::{AetherApp, CreateWorldRequest};
use aether_test_engine::LoopbackEngine;
use aether_world_manager::GameMode;
use std::time::Duration;

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aether-integration-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn session_json(world_id: &str) -> String {
    format!(r#"{{"world_id":"{world_id}","render_distance":8}}"#)
}

#[test]
fn application_shell_end_to_end() {
    let root = scratch("e2e");

    // -- storage layout
    let mut app = AetherApp::open(root.clone()).unwrap();
    for sub in ["worlds", "backups", "versions", "mods", "control-profiles", "logs", "trash"] {
        assert!(root.join(sub).is_dir(), "missing storage dir {sub}");
    }

    // -- settings: modify, persist, reopen
    let mut settings = app.settings().clone();
    settings.graphics.render_distance = 16;
    settings.graphics.resolution_scale = 0.75;
    app.save_settings(settings).unwrap();
    drop(app);
    let mut app = AetherApp::open(root.clone()).unwrap();
    assert_eq!(app.settings().graphics.render_distance, 16);
    assert!((app.settings().graphics.resolution_scale - 0.75).abs() < 1e-6);

    // -- corrupt settings must not crash (MTS-001 12)
    std::fs::write(root.join("settings.toml"), "not [valid toml").unwrap();
    let app2 = AetherApp::open(root.clone());
    assert!(app2.is_ok(), "malformed settings fall back to defaults");
    drop(app2);

    let mut app = AetherApp::open(root.clone()).unwrap();

    // -- world lifecycle
    let world = app
        .create_world(&CreateWorldRequest {
            name: "Integration World".to_owned(),
            game_mode: GameMode::Hardcore,
            seed: Some(-1234567890),
        })
        .unwrap();
    assert!(world.id.contains("integration-world"));
    assert_eq!(world.game_mode, GameMode::Hardcore);
    assert_eq!(world.seed, Some(-1234567890));
    assert_eq!(app.list_worlds().len(), 1);

    // -- control profiles
    let profile = app.control_profile("default").unwrap();
    assert!(profile.buttons.len() >= 8);
    let mut overlapping = profile.clone();
    overlapping.buttons.push(overlapping.buttons[0].clone());
    assert!(
        app.save_control_profile(overlapping.clone()).is_err(),
        "overlap rejected at save time"
    );
    // store a valid custom profile
    let mut custom = profile.clone();
    custom.name = "custom".into();
    custom.buttons[0].x = 0.60;
    app.save_control_profile(custom.clone()).unwrap();
    assert!(app
        .list_control_profiles()
        .iter()
        .any(|n| n == "custom"));

    // -- engine selection rules
    let engines = app.engine_list();
    assert!(engines.iter().any(|e| e.id == EngineId::Native));
    // native adapter is honestly unavailable:
    let err = app.session_start(EngineId::Native, &world.id, None).unwrap_err();
    assert!(err.to_string().contains("Horizon upstream not vendored"));

    // -- loopback session: full lifecycle
    app.session_start(EngineId::Test, &world.id, Some(8)).unwrap();
    assert_eq!(app.session_status(), EngineStatus::Running);

    app.send_input(InputEvent::move_vec(0.0, -1.0)).unwrap();
    app.send_input(InputEvent::look(0.25, -0.25)).unwrap();
    app.send_input(InputEvent::key("Space", true)).unwrap();
    app.send_input(InputEvent::touch_start(0.5, 0.5, 1)).unwrap();

    std::thread::sleep(Duration::from_millis(300));

    // -- event delivery
    let mut frames = 0;
    let mut others = 0;
    while let Some(envelope) = app.poll_event() {
        let v: serde_json::Value = serde_json::from_str(&envelope).unwrap();
        match v["kind"].as_str().unwrap_or("") {
            "frame" => frames += 1,
            _ => others += 1,
        }
    }
    assert!(frames > 5, "received {frames} frame events");
    assert!(others >= 1, "state events also delivered");

    // -- telemetry
    let snap = app.perf_snapshot().unwrap();
    assert!(snap.fps > 30.0, "fps {}", snap.fps);
    assert!(snap.one_percent_low_fps > 30.0);
    assert_eq!(snap.render_distance, 8);
    assert!(snap.rss_kb.is_some(), "linux rss probe worked");

    // -- pause/resume/stop
    app.pause().unwrap();
    assert_eq!(app.session_status(), EngineStatus::Paused);
    app.resume().unwrap();
    app.stop().unwrap();
    assert_eq!(app.session_status(), EngineStatus::Stopped);

    // -- backup + verify
    let backup = app.backup_world(&world.id).unwrap();
    assert!(backup.join("manifest.json").is_file());
    assert!(aether_storage::verify_backup(&backup).is_ok());

    // -- doctor
    let doctor = app.doctor();
    assert!(doctor.worlds_count >= 1);
    assert!(!doctor.engines.is_empty());
    assert_eq!(doctor.abi_version, 1);
}

#[test]
fn engine_manager_rules_are_enforced() {
    // The manager's no-silent-switch and lifecycle discipline, exercised
    // directly with a loopback engine.
    use aether_api::{EngineConfig, EngineError};
    use aether_engine_manager::EngineManager;

    let mut m = EngineManager::new();
    m.register(Box::new(LoopbackEngine::new()));

    // incompatible render distance is a hard error
    let mut cfg = EngineConfig::default();
    cfg.render_distance = 40; // beyond app cap of 32
    assert!(matches!(
        m.select(EngineId::Test, cfg),
        Err(EngineError::InvalidConfig(_))
    ));

    // unregistered engine is Unavailable, never a fallback to another
    let mut m2 = EngineManager::new();
    m2.register(Box::new(LoopbackEngine::new()));
    assert!(matches!(
        m2.select(EngineId::Java, EngineConfig::default()),
        Err(EngineError::Unavailable(_))
    ));
}

#[test]
fn version_manager_install_plan_and_checksums() {
    use aether_version_manager::{
        build_install_plan, engine_support, verify_sha1, InMemorySource, ManifestSource,
        VersionEntry, VersionKind, VersionManifest,
    };

    let manifest = VersionManifest {
        latest: aether_version_manager::LatestVersions {
            release: "26.3".into(),
            snapshot: "26.4-s1".into(),
        },
        versions: vec![VersionEntry {
            id: "26.3".into(),
            kind: VersionKind::Release,
            url: "https://piston-meta.example/26.3".into(),
            sha1: Some("a9993e364706816aba3e25717850c26c9cd0d89d".into()),
            size: Some(1),
            released: None,
        }],
    };
    let source = InMemorySource {
        manifest: manifest.clone(),
        files: vec![("26.3".into(), b"abc".to_vec())],
    };

    let fetched = source.fetch_manifest().unwrap();
    let entry = fetched.find("26.3").unwrap();
    let bytes = source.fetch_file(entry).unwrap();
    assert!(verify_sha1(&bytes, "a9993e364706816aba3e25717850c26c9cd0d89d").is_ok());

    let plan = build_install_plan(&manifest, "26.3").unwrap();
    assert_eq!(plan.len(), 5);

    // engine support gate: only 26.3 on native, from audits
    assert_eq!(engine_support("26.3"), vec![EngineId::Native]);
    assert!(engine_support("25.5").is_empty());
}

#[test]
fn jvm_research_gate_tool_works() {
    // Java 25 (major 69) class header: what a Minecraft 26.3 build targets.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xCAFEBABEu32.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&69u16.to_be_bytes());
    bytes.extend_from_slice(&15u16.to_be_bytes());

    let info = classfile_probe::probe(&bytes).unwrap();
    assert_eq!(info.requires_java, 25);
    assert!(info.within_ristretto_audited_range);

    // Java 27-class files (major 71) are parseable but outside Ristretto's
    // audited range: the gate flags it.
    let mut future = bytes.clone();
    future[6] = 0;
    future[7] = 71;
    let flagged = classfile_probe::probe(&future).unwrap();
    assert!(!flagged.within_ristretto_audited_range);
}

#[test]
fn input_math_is_sane_end_to_end() {
    use aether_input::{LookFilter, VirtualJoystick};

    let stick = VirtualJoystick::new(0.15);
    let (x, y) = stick.vector(1.0, 0.0);
    assert!((x * x + y * y - 1.0).abs() < 1e-4);

    let filter = LookFilter::new(1.5, false);
    let (dx, dy) = filter.delta(0.2, 0.1);
    assert!((dx - 0.3).abs() < 1e-6);
    assert!((dy + 0.15).abs() < 1e-6);
}

#[test]
fn performance_telemetry_measures_real_memory() {
    // The memory probe reads /proc on Linux build hosts: a real number,
    // not a placeholder.
    if let Some(kb) = aether_performance::memory_rss_kb() {
        assert!(kb > 512, "rss {kb} KiB");
    }
}
