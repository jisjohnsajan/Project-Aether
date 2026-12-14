//! aether-cli — the operator entry point of the Project Aether backend.
//!
//! Commands:
//! * `manifest`            — fetch + summarize the real Mojang version manifest
//! * `inspect <id>`        — full metadata inspection for one version
//! * `audit-versions`      — compatibility table across Minecraft generations
//! * `prepare <id>`        — download + verify libraries, natives, client jar
//! * `runtimes`            — list discovered Java runtimes
//! * `install-runtime <m>` — install an Adoptium JDK into aether-data/runtimes
//! * `launch <id>`         — launch the original game jar through a real JVM
//!                           (`--dry-run` prints the generated command)
//! * `report <id>`         — show the latest crash report for a version
//! * `keymap <id>`         — semantic-input -> Java keymap table for a version

use aether_foundation::{AetherError, AETHER_VERSION, LAUNCHER_NAME, Result};
use diagnostics;
use download_manager::Downloader;
use game_launcher::{build_plan, LaunchContext};
use graphics_core;
use input_core::ALL_BUTTON_ACTIONS;
use input_java;
use jvm_host::{DesktopProcessHost, JvmHost};
use jvm_host::inproc::{locate_libjvm, InProcessJvm};
use library_manager::{resolve, build_classpath};
use metadata::VersionManifest;
use runtime_manager::{discover, install_adoptium_jdk, probe_binary, requirement_for, select, JvmOptions, RuntimeSelection};
use std::path::PathBuf;
use version_manager::{load_or_fetch_detail, prepare, PrepareOptions};

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        print_usage();
        return 2;
    }
    let cmd = args[0].clone();
    let rest: Vec<String> = args[1..].to_vec();
    let result = match cmd.as_str() {
        "version" => {
            println!("aether-backend {AETHER_VERSION} (launcher name: {LAUNCHER_NAME})");
            Ok(0)
        }
        "manifest" => cmd_manifest(&rest),
        "inspect" => cmd_inspect(&rest),
        "audit-versions" => cmd_audit_versions(&rest),
        "prepare" => cmd_prepare(&rest),
        "runtimes" => cmd_runtimes(&rest),
        "install-runtime" => cmd_install_runtime(&rest),
        "launch" => cmd_launch(&rest),
        "jvm-smoke" => cmd_jvm_smoke(&rest),
        "report" => cmd_report(&rest),
        "keymap" => cmd_keymap(&rest),
        _ => {
            print_usage();
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

fn print_usage() {
    println!("aether — Project Aether backend CLI");
    println!();
    println!("  version                 show backend version");
    println!("  manifest                fetch + summarize the Mojang version manifest");
    println!("  inspect <id>            inspect one version's metadata");
    println!("  audit-versions [ids...] compatibility table (defaults to a sample set)");
    println!("  prepare <id> [--no-client] [--assets]  download+verify game files");
    println!("  runtimes                list discovered Java runtimes");
    println!("  install-runtime <major> install an Adoptium JDK for development");
    println!("  launch <id> [flags]    launch the original game (see --help below)");
    println!("    --dry-run             print the generated command instead of running");
    println!("    --heap <MB>           JVM -Xmx (default 1024)");
    println!("    --timeout <secs>       kill the game after N seconds (default 120)");
    println!("    --player <name>        offline player name (default Player)");
    println!("    --java <path>          force a specific java executable");
    println!("    --allow-incompatible-java  override the runtime compatibility table");
    println!("  jvm-smoke [class]       host a real JVM IN-PROCESS (JNI) and probe it");
    println!("                          (optional: binary name to resolve, e.g. com/mojang/brigadier/CommandDispatcher)");
    println!("  report <id>             show the latest crash report for a version");
    println!("  keymap <id>             semantic input -> Java keymap table");
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn bootstrap() -> Result<(aether_foundation::AetherPaths, aether_foundation::AetherConfig)> {
    let paths = aether_foundation::AetherPaths::from_env();
    let cfg = aether_foundation::AetherConfig::load(&paths);
    paths.ensure()?;
    Ok((paths, cfg))
}

fn positionals(args: &[String]) -> Vec<String> {
    args.iter().filter(|a| !a.starts_with("--")).cloned().collect()
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let idx = args.iter().position(|a| a == name)?;
    args.get(idx + 1)
        .map(|s| s.to_string())
        .filter(|s| !s.starts_with("--"))
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}...")
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn print_tail(title: &str, lines: &[String], n: usize) {
    println!("--- {title} ---");
    let start = lines.len().saturating_sub(n);
    for l in &lines[start..] {
        println!("{l}");
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

fn cmd_manifest(args: &[String]) -> Result<i32> {
    let (_paths, cfg) = bootstrap()?;
    let _ = args;
    let m = fetch_manifest(&cfg)?;
    println!("Mojang version manifest ({})", cfg.manifest_url);
    println!("  latest release  : {}", m.latest.release);
    println!("  latest snapshot : {}", m.latest.snapshot);
    println!("  total versions  : {}", m.versions.len());
    println!("  releases        : {}", m.count_by_kind("release"));
    println!("  snapshots       : {}", m.count_by_kind("snapshot"));
    println!("  old_beta        : {}", m.count_by_kind("old_beta"));
    println!("  old_alpha       : {}", m.count_by_kind("old_alpha"));
    Ok(0)
}

fn cmd_inspect(args: &[String]) -> Result<i32> {
    let id = positionals(args)
        .first()
        .cloned()
        .ok_or_else(|| AetherError::Other("usage: inspect <version-id>".into()))?;
    let (paths, cfg) = bootstrap()?;
    let m = fetch_manifest(&cfg)?;
    let d = load_or_fetch_detail(&paths, &m, &id, cfg.http_timeout_secs)?;
    let platform = aether_foundation::Platform::current();
    let resolved = resolve(&d, &platform, &cfg.libraries_fallback_url);
    let req = requirement_for(&d);

    println!("version       : {}", d.id);
    println!("type          : {}", d.kind.as_deref().unwrap_or("n/a"));
    println!(
        "arg format    : {}",
        if d.uses_new_arguments() { "new (arguments.game/jvm)" } else { "old (minecraftArguments)" }
    );
    if let Some(t) = &d.minecraftArguments {
        println!("  game args template: {}", trunc(t, 160));
    }
    println!("main class    : {}", d.main_class());
    println!(
        "java runtime  : component={} major={} ({})",
        req.component,
        req.major,
        match d.java_requirement_raw() {
            Some(_) => "from version metadata",
            None => "fallback heuristic (metadata lacks javaVersion)",
        }
    );
    println!("asset index   : {}", d.asset_index_id());
    println!(
        "libraries     : {} total -> {} artifacts + {} natives ({}, {} skipped for this platform)",
        d.libraries.len(),
        resolved.artifacts.len(),
        resolved.natives.len(),
        platform.mojang_os(),
        resolved.skipped.len()
    );
    for s in &resolved.skipped {
        println!("    skipped: {s}");
    }
    match d.client_download() {
        Some(cd) => println!(
            "client jar    : {} ({} bytes, sha1 {})",
            cd.url,
            cd.size.unwrap_or(0),
            cd.sha1.as_deref().unwrap_or("n/a")
        ),
        None => println!("client jar    : NOT AVAILABLE in metadata"),
    }
    println!("input era     : {:?}", input_java::era_for_version(&d.id));
    println!("gl generation : {:?}", graphics_core::gl_generation_for(&d.id));
    Ok(0)
}

fn cmd_audit_versions(args: &[String]) -> Result<i32> {
    let (paths, cfg) = bootstrap()?;
    let m = fetch_manifest(&cfg)?;
    let mut ids: Vec<String> = vec![
        "1.8.9".into(),
        "1.12.2".into(),
        "1.16.5".into(),
        "1.17.1".into(),
        "1.18.2".into(),
        "1.19.4".into(),
        "1.20.4".into(),
        "1.20.5".into(),
        "1.21.1".into(),
    ];
    ids.push(m.latest.release.clone());
    ids.push(m.latest.snapshot.clone());
    for a in positionals(args) {
        if !ids.contains(&a) {
            ids.push(a);
        }
    }

    let platform = aether_foundation::Platform::current();
    println!("| Version | Type | Args | Java component | Java major | Main class | Asset index | Artifacts | natives-linux |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for id in &ids {
        if m.find(id).is_none() {
            eprintln!("  (skipping unknown id {id})");
            continue;
        }
        let d = load_or_fetch_detail(&paths, &m, id, cfg.http_timeout_secs)?;
        let resolved = resolve(&d, &platform, &cfg.libraries_fallback_url);
        let req = requirement_for(&d);
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            d.id,
            d.kind.as_deref().unwrap_or("-"),
            if d.uses_new_arguments() { "new" } else { "old" },
            req.component,
            req.major,
            d.main_class(),
            d.asset_index_id(),
            resolved.artifacts.len(),
            resolved.natives.len(),
        );
    }
    Ok(0)
}

fn cmd_prepare(args: &[String]) -> Result<i32> {
    let id = positionals(args)
        .first()
        .cloned()
        .ok_or_else(|| AetherError::Other("usage: prepare <version-id> [--no-client] [--assets]".into()))?;
    let (paths, cfg) = bootstrap()?;
    let m = fetch_manifest(&cfg)?;
    let d = load_or_fetch_detail(&paths, &m, &id, cfg.http_timeout_secs)?;
    let opts = PrepareOptions {
        include_client: !flag(args, "--no-client"),
        include_assets: flag(args, "--assets"),
        platform: aether_foundation::Platform::current(),
    };
    println!("preparing {} (client: {}, assets: {}) ...", d.id, opts.include_client, opts.include_assets);
    let report = prepare(&paths, &d, &cfg, &opts)?;

    println!();
    println!("prepare report for {}:", report.version_id);
    if let Some((component, major)) = &report.java_required {
        println!("  java required        : {component} (major {major})");
    }
    println!("  library artifacts    : {}", report.libraries);
    println!("  native jars          : {}", report.natives_libs);
    if let Some(nd) = &report.natives_dir {
        println!("  native files         : {} extracted into {}", report.natives_files, nd.display());
    } else {
        println!("  native files         : 0 (no natives for this platform)");
    }
    println!("  skipped (platform)   : {}", report.skipped);
    match &report.client_jar {
        Some(p) => println!("  client jar           : {} (sha1 {})", p.display(), report.client_sha1.as_deref().unwrap_or("n/a")),
        None => println!("  client jar           : not downloaded"),
    }
    if let Some(idx) = &report.assets_index {
        println!("  asset index          : {idx}");
    }
    if let Some(n) = report.assets_installed {
        println!("  asset objects        : {n}");
    }
    println!(
        "  downloaded bytes     : {} ({:.1} MB)",
        report.downloaded_bytes,
        report.downloaded_bytes as f64 / 1048576.0
    );
    if let Some(cp) = &report.classpath {
        let entries = cp.matches(cfg_is_unix_sep()).map(|_| 1u32).sum::<u32>() + 1;
        println!("  classpath entries    : {entries}");
    }
    if report.failures.is_empty() {
        println!("  failures             : none");
        Ok(0)
    } else {
        println!("  FAILURES ({}):", report.failures.len());
        for f in &report.failures {
            println!("    - {f}");
        }
        Ok(1)
    }
}

fn cfg_is_unix_sep() -> char {
    if cfg!(windows) {
        ';'
    } else {
        ':'
    }
}

fn cmd_runtimes(_args: &[String]) -> Result<i32> {
    let (paths, _cfg) = bootstrap()?;
    let arch = aether_foundation::Platform::current().arch;
    let runtimes = discover(&paths, arch);
    if runtimes.is_empty() {
        println!("no Java runtimes discovered (looked at JAVA_HOME, PATH, {})", paths.runtimes().display());
        return Ok(1);
    }
    println!("discovered Java runtimes:");
    for r in &runtimes {
        println!(
            "  {:<28} major={:<3} vendor={:<10} arch={:<8} source={} home={}",
            r.exe.display(),
            r.major,
            trunc(&r.vendor, 10),
            format!("{:?}", r.arch),
            r.source,
            r.home.as_ref().map(|h| h.display().to_string()).unwrap_or_else(|| "-".into())
        );
    }
    Ok(0)
}

fn cmd_install_runtime(args: &[String]) -> Result<i32> {
    let major: u32 = positionals(args)
        .first()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| AetherError::Other("usage: install-runtime <major>  (e.g. 17, 21)".into()))?;
    let (paths, cfg) = bootstrap()?;
    let dl = Downloader::from_config(&cfg);
    let arch = aether_foundation::Platform::current().arch;
    println!("installing Adoptium JDK {major} ({arch:?}) ...");
    let info = install_adoptium_jdk(&paths, major, arch, &dl, cfg.http_timeout_secs)?;
    println!(
        "installed: Java {} (vendor {}) at {}",
        info.major,
        info.vendor,
        info.home.map(|h| h.display().to_string()).unwrap_or_default()
    );
    Ok(0)
}

fn cmd_launch(args: &[String]) -> Result<i32> {
    let id = positionals(args)
        .first()
        .cloned()
        .ok_or_else(|| AetherError::Other("usage: launch <version-id> [--dry-run] [--heap MB] [--timeout secs] [--player name] [--java path] [--allow-incompatible-java]".into()))?;
    let (paths, cfg) = bootstrap()?;
    let m = fetch_manifest(&cfg)?;
    let d = load_or_fetch_detail(&paths, &m, &id, cfg.http_timeout_secs)?;
    let platform = aether_foundation::Platform::current();

    // Pre-flight: the original client jar must be present and natives extracted.
    let client_jar = paths.version_jar(&id);
    if !client_jar.exists() {
        return Err(AetherError::Other(format!(
            "client jar missing: {} - run `aether prepare {id}` first",
            client_jar.display()
        )));
    }
    // Natives: LWJGL2-era versions extract into natives/; modern versions ship
    // natives as rule-gated classpath artifacts (…:natives-linux). Either counts.
    let natives_dir = paths.natives_dir(&id);
    let resolved = resolve(&d, &platform, &cfg.libraries_fallback_url);
    let natives_extracted = std::fs::read_dir(&natives_dir)
        .map(|it| it.count())
        .unwrap_or(0)
        > 0;
    let natives_on_classpath = resolved
        .artifacts
        .iter()
        .any(|l| l.rel_path.contains("natives-"));
    if !natives_extracted && !natives_on_classpath {
        return Err(AetherError::Other(format!(
            "no natives available (dir {} empty, none on classpath) - run `aether prepare {id}` first",
            natives_dir.display()
        )));
    }
    let classpath = build_classpath(&paths, &resolved, &client_jar);
    let mut ctx = LaunchContext::offline(&paths, &d, classpath);
    if let Some(player) = flag_value(args, "--player") {
        ctx.player_name = player;
    }
    if let (Some(w), Some(h)) = (flag_value(args, "--width"), flag_value(args, "--height")) {
        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
            ctx.resolution = Some((w, h));
        }
    }

    // Runtime selection (with optional manual override).
    let req = requirement_for(&d);
    let mut runtimes = discover(&paths, platform.arch);
    if let Some(java) = flag_value(args, "--java") {
        let exe = PathBuf::from(&java);
        if !exe.exists() {
            return Err(AetherError::Other(format!("--java path does not exist: {java}")));
        }
        if let Some(rt) = probe_binary(&exe, "manual-override", platform.arch) {
            runtimes.insert(0, rt);
        } else {
            return Err(AetherError::Other(format!("could not probe java at {java}")));
        }
    }
    if runtimes.is_empty() {
        return Err(AetherError::NoRuntime { component: req.component.clone(), required: req.major });
    }

    let selection: RuntimeSelection = match select(&runtimes, &req) {
        Ok(s) => s,
        Err(err) => {
            if flag(args, "--allow-incompatible-java") {
                let best = runtimes
                    .iter()
                    .max_by_key(|r| r.major)
                    .cloned()
                    .ok_or_else(|| AetherError::Other("no runtimes discovered".into()))?;
                println!(
                    "warning: compatibility override - using Java {} for requirement Java {}",
                    best.major, req.major
                );
                RuntimeSelection {
                    runtime: best,
                    warnings: vec!["compatibility check overridden by --allow-incompatible-java".into()],
                    exact: false,
                }
            } else {
                return Err(err);
            }
        }
    };
    for w in &selection.warnings {
        println!("note: {w}");
    }

    let heap = flag_value(args, "--heap")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1024);
    let timeout = flag_value(args, "--timeout")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(120);
    let opts = JvmOptions { heap_mb: Some(heap), ..Default::default() };
    let plan = build_plan(&d, &ctx, &platform, &selection.runtime, &opts);

    if flag(args, "--dry-run") {
        println!("java exe   : {}", plan.java_exe.display());
        println!("jvm args   : {}", plan.jvm_args.join(" "));
        println!("main class : {}", plan.main_class);
        println!("game args  : {}", plan.game_args.join(" "));
        println!();
        println!("{}", plan.command_string());
        return Ok(0);
    }

    let log_dir = paths.logs().join(&id).join(now_secs().to_string());
    println!(
        "launching {} with Java {} ({}) heap {heap}m timeout {timeout}s",
        d.id,
        selection.runtime.major,
        selection.runtime.exe.display()
    );
    println!("logs -> {}", log_dir.display());

    let host = DesktopProcessHost;
    let handle = host.start(&plan, &log_dir)?;
    let exit = handle.wait(timeout)?;

    let game_log = diagnostics::file_tail(&plan.game_dir.join("logs").join("latest.log"), 30);
    print_tail("stdout tail", &exit.stdout_tail, 30);
    print_tail("stderr tail", &exit.stderr_tail, 30);
    if !game_log.is_empty() {
        print_tail("game latest.log tail", &game_log, 30);
    }

    if exit.code == Some(0) && !exit.timed_out {
        println!("game exited cleanly (code 0)");
        return Ok(0);
    }

    let runtime_desc = format!(
        "{} (major {}, source {})",
        selection.runtime.vendor,
        selection.runtime.major,
        selection.runtime.source
    );
    let report = diagnostics::build_report(
        &d.id,
        &runtime_desc,
        "not selected (desktop process launch)",
        exit.code,
        exit.timed_out,
        exit.stdout_tail.clone(),
        exit.stderr_tail.clone(),
        game_log,
    );
    let (_json, txt) = diagnostics::write_reports(&log_dir, &report)?;
    println!();
    println!("exit code: {:?}{}", exit.code, if exit.timed_out { " (timed out)" } else { "" });
    for c in &report.suspected_causes {
        println!("suspected cause: {c}");
    }
    println!("crash report: {}", txt.display());
    Ok(exit.code.unwrap_or(1))
}

fn cmd_jvm_smoke(args: &[String]) -> Result<i32> {
    let version_id = flag_value(args, "--version");
    let mut positional_args = positionals(args);
    // `--version <id>`'s value also shows up as a positional; remove it.
    if let Some(v) = &version_id {
        positional_args.retain(|p| p != v);
    }
    let class_arg = positional_args.into_iter().next();

    if let Some(id) = version_id {
        // Full chain: real installed version -> real classpath -> in-process JVM.
        let (paths, cfg) = bootstrap()?;
        let m = fetch_manifest(&cfg)?;
        let d = load_or_fetch_detail(&paths, &m, &id, cfg.http_timeout_secs)?;
        let platform = aether_foundation::Platform::current();
        let client_jar = paths.version_jar(&id);
        if !client_jar.exists() {
            return Err(AetherError::Other(format!(
                "client jar missing: {} - run `aether prepare {id}` first",
                client_jar.display()
            )));
        }
        let resolved = resolve(&d, &platform, &cfg.libraries_fallback_url);
        let classpath = build_classpath(&paths, &resolved, &client_jar);
        let natives_dir = paths.natives_dir(&id);
        let libjvm = locate_libjvm().ok_or_else(|| {
            AetherError::Unsupported("no JVM library found (set AETHER_LIBJVM or JAVA_HOME)".into())
        })?;
        println!("libjvm: {}", libjvm.display());
        println!("creating JVM in-process with the real {} classpath ...", id);
        let jvm = InProcessJvm::create(
            &libjvm,
            &[
                format!("-Djava.class.path={classpath}"),
                format!("-Djava.library.path={}", natives_dir.display()),
                "-Xmx512m".to_string(),
            ],
        )?;
        let version = jvm.system_property("java.version")?;
        println!("hosted JVM: java.version={version}");
        let class = class_arg
            .map(|c| c.replace('.', "/"))
            .unwrap_or_else(|| d.main_class().replace('.', "/"));
        let found = jvm.class_exists(&class)?;
        println!("class {class}: {}", if found { "RESOLVED" } else { "NOT FOUND" });
        let main_ok = found;
        jvm.destroy()?;
        if main_ok {
            println!("JVM-SMOKE: PASS (Rust hosted a real JVM in-process and resolved {class} over the real classpath)");
            Ok(0)
        } else {
            eprintln!("JVM-SMOKE: FAIL ({class} did not resolve on the classpath)");
            Ok(3)
        }
    } else {
        // Plain smoke: boot a real JVM in-process and probe the JDK itself.
        let libjvm = locate_libjvm().ok_or_else(|| {
            AetherError::Unsupported(
                "no JVM library found: set AETHER_LIBJVM or JAVA_HOME, or install a JRE/JDK".into(),
            )
        })?;
        println!("libjvm: {}", libjvm.display());
        println!("creating JVM in-process via JNI_CreateJavaVM ...");
        let jvm = InProcessJvm::create(&libjvm, &["-Xmx128m".to_string()])?;
        let version = jvm.system_property("java.version")?;
        let vm_name = jvm.system_property("java.vm.name").unwrap_or_default();
        let vendor = jvm.system_property("java.vendor").unwrap_or_default();
        println!("hosted JVM: {} / {} / {}", version, vm_name, vendor);
        match class_arg {
            Some(c) => {
                let found = jvm.class_exists(&c.replace('.', "/"))?;
                println!("class {}: {}", c, if found { "resolved" } else { "NOT found (is the jar on the classpath?)" });
                if !found {
                    jvm.destroy()?;
                    return Ok(3);
                }
            }
            None => {
                let ok = jvm.class_exists("java/lang/String")?;
                println!("class java/lang/String: {}", if ok { "resolved" } else { "FAILED" });
                if !ok {
                    jvm.destroy()?;
                    return Ok(3);
                }
            }
        }
        println!("DestroyJavaVM: ok");
        jvm.destroy()?;
        println!("JVM-SMOKE: PASS (Rust hosted a real JVM in-process via JNI)");
        Ok(0)
    }
}

fn cmd_report(args: &[String]) -> Result<i32> {
    let id = positionals(args)
        .first()
        .cloned()
        .ok_or_else(|| AetherError::Other("usage: report <version-id>".into()))?;
    let (paths, _cfg) = bootstrap()?;
    let base = paths.logs().join(&id);
    let mut reports: Vec<PathBuf> = Vec::new();
    if let Ok(runs) = std::fs::read_dir(&base) {
        for run in runs.flatten() {
            if let Ok(files) = std::fs::read_dir(run.path()) {
                for f in files.flatten() {
                    if f.file_name().to_string_lossy() == "crash-report.txt" {
                        reports.push(f.path());
                    }
                }
            }
        }
    }
    if reports.is_empty() {
        println!("no crash reports for {id}");
        return Ok(0);
    }
    reports.sort();
    let latest = reports.last().unwrap();
    println!("--- {} ---", latest.display());
    print!("{}", std::fs::read_to_string(latest)?);
    Ok(0)
}

fn cmd_keymap(args: &[String]) -> Result<i32> {
    let id = positionals(args)
        .first()
        .cloned()
        .ok_or_else(|| AetherError::Other("usage: keymap <version-id>".into()))?;
    let era = input_java::era_for_version(&id);
    println!("semantic input -> Java keymap for {id} (era: {era:?})");
    println!();
    println!("| Semantic action | LWJGL2 code | GLFW3 code |");
    println!("|---|---|---|");
    for a in ALL_BUTTON_ACTIONS {
        let l2 = input_java::key_for(*a, input_java::McInputEra::Lwjgl2)
            .map(|k| k.to_string())
            .or_else(|| input_java::mouse_button_for(*a).map(|b| format!("mouse {b}")));
        let g3 = input_java::key_for(*a, input_java::McInputEra::Glfw3)
            .map(|k| k.to_string())
            .or_else(|| input_java::mouse_button_for(*a).map(|b| format!("mouse {b}")));
        println!(
            "| {} | {} | {} |",
            input_java::action_name(*a),
            l2.unwrap_or_else(|| "-".into()),
            g3.unwrap_or_else(|| "-".into())
        );
    }
    println!();
    println!(
        "Hotbar: slot n -> LWJGL2 key {} .. {}, GLFW3 key {} .. {} (translate_hotbar)",
        input_java::hotbar_key(1, input_java::McInputEra::Lwjgl2).unwrap(),
        input_java::hotbar_key(9, input_java::McInputEra::Lwjgl2).unwrap(),
        input_java::hotbar_key(1, input_java::McInputEra::Glfw3).unwrap(),
        input_java::hotbar_key(9, input_java::McInputEra::Glfw3).unwrap()
    );
    println!("Look: translate_look(dx, dy, sensitivity) -> relative mouse movement");
    Ok(0)
}

fn fetch_manifest(cfg: &aether_foundation::AetherConfig) -> Result<VersionManifest> {
    VersionManifest::fetch(&cfg.manifest_url, cfg.http_timeout_secs)
}
