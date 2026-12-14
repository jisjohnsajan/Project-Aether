//! Live integration: the full "genuine JVM" chain against real Mojang
//! servers, ending with **real Mojang code running inside the Rust-hosted
//! in-process JVM**:
//!
//! 1. fetch the real version manifest (piston-meta),
//! 2. fetch the real `1.20.1` version JSON,
//! 3. resolve its libraries for this platform,
//! 4. download a real Mojang library jar with SHA-1 verification,
//! 5. create an in-process JVM (`JNI_CreateJavaVM` through `libjvm.so`),
//!    with that jar on the classpath,
//! 6. resolve a real Mojang class and execute a real Mojang static method.
//!
//! Gated behind `AETHER_LIVE=1` so offline test runs stay offline. Run with:
//! `AETHER_LIVE=1 cargo test -p jvm-host --test live_mojang_in_jvm -- --nocapture`

use aether_foundation::{AetherPaths, Platform};
use download_manager::{DownloadTask, Downloader};
use jvm_host::inproc::{locate_libjvm, InProcessJvm};
use library_manager::{download_tasks, resolve};
use metadata::{VersionDetail, VersionManifest, LIBRARIES_FALLBACK_URL, MANIFEST_URL};

#[test]
fn real_mojang_library_loads_and_runs_in_rust_hosted_jvm() {
    if std::env::var("AETHER_LIVE").ok().as_deref() != Some("1") {
        eprintln!("SKIP real_mojang_library_loads_and_runs_in_rust_hosted_jvm: set AETHER_LIVE=1");
        return;
    }

    // 1. Real manifest.
    let manifest = VersionManifest::fetch(MANIFEST_URL, 30).expect("fetch version manifest");
    eprintln!(
        "  manifest: {} versions, latest release = {}",
        manifest.versions.len(),
        manifest.latest.release
    );
    let entry = manifest.find("1.20.1").expect("1.20.1 must exist in the real manifest");

    // 2. Real version JSON.
    let detail: VersionDetail =
        VersionDetail::fetch(&entry.url, 30).expect("fetch 1.20.1 version json");
    assert_eq!(detail.main_class(), "net.minecraft.client.main.Main");
    let (component, major) = detail
        .java_requirement_raw()
        .expect("1.20.1 must declare javaVersion");
    eprintln!(
        "  1.20.1: mainClass={}, java component {component} (major {major})",
        detail.main_class()
    );

    // 3. Resolve libraries for this platform.
    let platform = Platform::current();
    let resolved = resolve(&detail, &platform, LIBRARIES_FALLBACK_URL);
    eprintln!(
        "  libraries resolved: {} artifacts, {} natives entries",
        resolved.artifacts.len(),
        resolved.natives.len()
    );

    // 4. Download the real Mojang brigadier jar with SHA-1 verification.
    let root = std::env::temp_dir().join(format!("aether-live-{}", std::process::id()));
    let paths = AetherPaths::new(&root);
    paths.ensure().expect("create install layout");
    let tasks: Vec<DownloadTask> = download_tasks(&paths, &resolved).expect("library download tasks");
    let brigadier = tasks
        .iter()
        .find(|t| {
            t.url.contains("com/mojang/brigadier")
                && t.url.ends_with(".jar")
                && !t.url.contains("sources")
        })
        .expect("brigadier jar must be among the real 1.20.1 libraries");
    let dl = Downloader { timeout_secs: 30, retries: 2, quiet: false };
    let jar = dl.fetch(brigadier).expect("SHA-1-verified brigadier download");
    eprintln!(
        "  verified download: {} ({} bytes, sha1 ok)",
        brigadier.url.rsplit('/').next().unwrap(),
        jar.size
    );
    assert!(jar.size > 10_000, "brigadier jar is ~100KB, got {}", jar.size);

    // 5. In-process JVM with the real jar on the classpath.
    let libjvm = locate_libjvm().expect("a JVM to host in-process");
    eprintln!("  hosting JVM from {}", libjvm.display());
    let classpath = jar.path.display().to_string();
    let jvm = InProcessJvm::create(
        &libjvm,
        &[format!("-Djava.class.path={classpath}"), "-Xmx256m".to_string()],
    )
    .expect("create in-process JVM over real Mojang classpath");

    // 6a. Resolve a real Mojang class through the JVM's classloader.
    assert!(
        jvm.class_exists("com/mojang/brigadier/CommandDispatcher").unwrap(),
        "real Mojang class must resolve in the hosted JVM"
    );
    // 6b. Execute real Mojang code (brigadier's LiteralArgumentBuilder.literal).
    let ran = jvm
        .call_static_object_with_strings(
            "com/mojang/brigadier/builder/LiteralArgumentBuilder",
            "literal",
            "(Ljava/lang/String;)Lcom/mojang/brigadier/builder/LiteralArgumentBuilder;",
            &["aether"],
        )
        .expect("static call on real Mojang code must not error");
    assert!(ran, "real Mojang static method must return a non-null builder");

    let version = jvm.system_property("java.version").unwrap();
    eprintln!(
        "  RESULT: JVM {version} (in-process, JNI) resolved and executed real Mojang brigadier code from a SHA-1-verified jar"
    );

    jvm.destroy().expect("destroy hosted JVM");
    let _ = std::fs::remove_dir_all(&root);
}
