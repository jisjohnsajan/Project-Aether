//! # aethercli
//!
//! Host-side command line for Project Aether's core: diagnostics,
//! selftest, world/settings/control-profile inspection. The same code
//! paths the mobile frontends drive through the C ABI.
//!
//! ```text
//! aethercli doctor [--root DIR]
//! aethercli selftest
//! aethercli engines [--root DIR]
//! aethercli worlds list|create NAME [--mode MODE] [--seed N]|backup ID [--root DIR]
//! aethercli settings show [--root DIR]
//! aethercli profiles list [--root DIR]
//! aethercli version
//! ```

use aether_api::EngineId;
use aether_core::{AetherApp, CreateWorldRequest};
use aether_world_manager::GameMode;
use std::path::PathBuf;
use std::time::Duration;

fn default_root() -> PathBuf {
    PathBuf::from(".local/aether-data")
}

fn open_app(root: Option<&str>) -> Result<AetherApp, String> {
    let root = root.map(PathBuf::from).unwrap_or_else(default_root);
    AetherApp::open(root).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        std::process::exit(2);
    }
    let root = flag_value(&args, "--root");
    let command = args[0].as_str();
    let rest: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--root")).collect();

    match command {
        "version" => println!("{}", AetherApp::version()),
        "doctor" => doctor(root.as_deref()),
        "engines" => engines(root.as_deref()),
        "selftest" => selftest(),
        "worlds" => worlds(&rest, root.as_deref()),
        "settings" => settings_command(root.as_deref()),
        "profiles" => profiles(root.as_deref()),
        other => {
            eprintln!("unknown command: {other}");
            print_usage();
            std::process::exit(2);
        }
    }
}

fn print_usage() {
    eprintln!(
        "usage: aethercli <command> [args] [--root DIR]\n\
         commands: doctor, selftest, engines, version,\n\
                   worlds list|create NAME [--mode MODE] [--seed N]|backup ID,\n\
                   settings show, profiles list"
    );
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == flag {
            return it.next().cloned();
        }
    }
    None
}

fn doctor(root: Option<&str>) {
    match open_app(root) {
        Ok(app) => {
            println!("{}", serde_json::to_string_pretty(&app.doctor()).unwrap());
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn engines(root: Option<&str>) {
    match open_app(root) {
        Ok(app) => {
            println!("{}", serde_json::to_string_pretty(&app.engine_list()).unwrap());
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn settings_command(root: Option<&str>) {
    match open_app(root) {
        Ok(app) => {
            println!("{}", app.settings().to_toml_string().unwrap());
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn profiles(root: Option<&str>) {
    match open_app(root) {
        Ok(app) => {
            for name in app.list_control_profiles() {
                println!("{name}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn worlds(rest: &[&String], root: Option<&str>) {
    if rest.is_empty() {
        eprintln!("usage: aethercli worlds list|create NAME [..]|backup ID");
        std::process::exit(2);
    }
    let app = match open_app(root) {
        Ok(app) => app,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    match rest[0].as_str() {
        "list" => {
            let worlds = app.list_worlds();
            println!("{}", serde_json::to_string_pretty(&worlds).unwrap());
        }
        "create" => {
            let name = rest.get(1).cloned().cloned().unwrap_or_default();
            let mode = flag_value(rest.iter().map(|s| s.to_string()).collect::<Vec<_>>().as_slice(), "--mode")
                .and_then(|m| parse_mode(&m))
                .unwrap_or(GameMode::Survival);
            let seed = flag_value(rest.iter().map(|s| s.to_string()).collect::<Vec<_>>().as_slice(), "--seed")
                .and_then(|s| s.parse::<i64>().ok());
            if name.is_empty() {
                eprintln!("error: world name required");
                std::process::exit(2);
            }
            let request = CreateWorldRequest {
                name,
                game_mode: mode,
                seed,
            };
            match app.create_world(&request) {
                Ok(desc) => println!("{}", serde_json::to_string_pretty(&desc).unwrap()),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        "backup" => {
            let id = rest.get(1).cloned().cloned().unwrap_or_default();
            match app.backup_world(&id) {
                Ok(path) => println!("backup written: {}", path.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        other => {
            eprintln!("unknown worlds subcommand: {other}");
            std::process::exit(2);
        }
    }
}

fn parse_mode(text: &str) -> Option<GameMode> {
    match text.to_ascii_lowercase().as_str() {
        "survival" => Some(GameMode::Survival),
        "creative" => Some(GameMode::Creative),
        "hardcore" => Some(GameMode::Hardcore),
        "spectator" => Some(GameMode::Spectator),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// Selftest: a real end-to-end exercise of the whole application shell on
// this machine — storage, settings, worlds, controls, engine lifecycle,
// input routing, event queue, performance telemetry, backups.
// Uses the LoopbackEngine diagnostic harness (never a fake game).
// ---------------------------------------------------------------------

fn selftest() {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut check = |name: &str, ok: bool| {
        if ok {
            passed += 1;
            println!("PASS {name}");
        } else {
            failed += 1;
            println!("FAIL {name}");
        }
    };

    let root = std::env::temp_dir().join(format!("aether-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    // 1. open the app
    let app = AetherApp::open(root.clone());
    check("app opens a fresh storage root", app.is_ok());
    let mut app = match app {
        Ok(a) => a,
        Err(e) => {
            println!("selftest aborted: {e}");
            std::process::exit(1);
        }
    };

    // 2. settings round trip
    let mut settings = app.settings().clone();
    settings.graphics.render_distance = 10;
    let saved = app.save_settings(settings.clone());
    check("settings save", saved.is_ok());

    // 3. reopen and confirm persistence
    drop(app);
    let app = AetherApp::open(root.clone());
    check("app reopens", app.is_ok());
    let mut app = match app {
        Ok(a) => a,
        Err(e) => {
            println!("selftest aborted: {e}");
            std::process::exit(1);
        }
    };
    check(
        "settings persisted (render_distance=10)",
        app.settings().graphics.render_distance == 10,
    );

    // 4. world creation + listing
    let world = app.create_world(&CreateWorldRequest {
        name: "Selftest World".into(),
        game_mode: GameMode::Survival,
        seed: Some(42),
    });
    check("world creation", world.is_ok());
    let world = world.unwrap();
    check("world listed", app.list_worlds().len() == 1);

    // 5. control profiles
    let profile = app.control_profile("default");
    check("default control profile loads", profile.is_ok());
    check(
        "left-handed profile is the mirror",
        app.control_profile("left-handed")
            .map(|p| p.handedness == aether_controls::Handedness::Left)
            .unwrap_or(false),
    );

    // 6. engine list contains the native adapter (unavailable by design)
    let engines = app.engine_list();
    check(
        "engine list contains native adapter",
        engines.iter().any(|e| e.id == EngineId::Native),
    );

    // 7. selecting the native engine reports the honest unavailable error
    let native_attempt = app.session_start(EngineId::Native, &world.id, None);
    check(
        "native engine honestly reports Unavailable (upstream not vendored)",
        matches!(
            native_attempt,
            Err(aether_core::AppError::Engine(aether_api::EngineError::Unavailable(_)))
        ),
    );

    // 8. loopback session: lifecycle + inputs + events + telemetry
    #[cfg(feature = "test-engine")]
    {
        let started = app.session_start(EngineId::Test, &world.id, Some(8));
        check("loopback session starts", started.is_ok());

        let inputs = app.send_input(aether_api::InputEvent::look(0.5, 0.5))
            .and_then(|_| app.send_input(aether_api::InputEvent::move_vec(0.0, -1.0)))
            .and_then(|_| app.send_input(aether_api::InputEvent::key("Space", true)));
        check("inputs route to the engine", inputs.is_ok());

        std::thread::sleep(Duration::from_millis(250));

        let events = {
            let mut n = 0;
            while app.poll_event().is_some() {
                n += 1;
            }
            n
        };
        check("engine events queue for polling", events > 0);

        let perf = app.perf_snapshot();
        check(
            "performance telemetry reports ~60 FPS",
            perf.map(|p| p.fps > 30.0 && p.one_percent_low_fps > 30.0)
                .unwrap_or(false),
        );

        let paused = app.pause();
        let resumed = app.resume();
        check("pause/resume", paused.is_ok() && resumed.is_ok());

        let stopped = app.stop();
        check("session stops", stopped.is_ok());
    }
    #[cfg(not(feature = "test-engine"))]
    {
        println!("SKIP loopback session (test-engine feature disabled)");
    }

    // 9. backups
    let backup = app.backup_world(&world.id);
    check("world backup written", backup.is_ok());
    if let Ok(path) = backup {
        check(
            "backup manifest verifies",
            aether_storage::verify_backup(&path).is_ok(),
        );
    }

    // 10. doctor
    let doctor = app.doctor();
    check(
        "doctor report is complete",
        doctor.version.contains("aether-core") && doctor.worlds_count >= 1 && !doctor.engines.is_empty(),
    );

    println!("\nselftest: {passed} passed, {failed} failed");
    let _ = std::fs::remove_dir_all(&root);
    if failed > 0 {
        std::process::exit(1);
    }
}
