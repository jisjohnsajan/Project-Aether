//! Live integration tests against **real Mojang services** (network required).
//!
//! These are the tests that prove the backend talks to the real metadata, uses
//! real URLs and enforces real checksums. Run explicitly:
//!
//! ```text
//! cargo test -p aether-cli --test live -- --ignored --nocapture
//! ```

use aether_foundation::AetherConfig;
use library_manager::resolve;
use metadata::{VersionDetail, VersionManifest, MANIFEST_URL};

fn manifest() -> VersionManifest {
    VersionManifest::fetch(MANIFEST_URL, 30).unwrap()
}

#[test]
#[ignore]
fn manifest_is_real() {
    let m = manifest();
    assert!(m.versions.len() > 700, "expected the full public manifest, got {}", m.versions.len());
    assert!(m.versions.iter().any(|v| v.id == "1.8.9"), "1.8.9 must exist in the manifest");
    assert!(!m.latest.release.is_empty());
}

#[test]
#[ignore]
fn java_requirements_across_minecraft_generations() {
    let m = manifest();
    // (version, expected component, expected major) — from real metadata.
    // Real Mojang metadata (verified live): component names and majors.
    let expectations: &[(&str, &str, u32)] = &[
        ("1.8.9", "jre-legacy", 8),
        ("1.16.5", "jre-legacy", 8),
        ("1.17.1", "java-runtime-alpha", 16),
        ("1.18.2", "java-runtime-beta", 17),
        ("1.20.4", "java-runtime-gamma", 17),
        ("1.21.1", "java-runtime-delta", 21),
    ];
    for (id, component, major) in expectations {
        let entry = m.find(id).unwrap_or_else(|| panic!("{id} missing from manifest"));
        let d = VersionDetail::fetch(&entry.url, 30).unwrap();
        let got = d.java_requirement_raw().unwrap_or_else(|| panic!("{id} has no javaVersion"));
        assert_eq!(&got.0, component, "component mismatch for {id}");
        assert_eq!(got.1, *major, "major mismatch for {id}");
    }
}

#[test]
#[ignore]
fn downloads_and_verifies_a_real_library() {
    use download_manager::{DownloadTask, Downloader};

    let m = manifest();
    let entry = m.find("1.20.4").unwrap();
    let d = VersionDetail::fetch(&entry.url, 30).unwrap();
    assert!(d.client_download().is_some(), "client download descriptor missing");

    let platform = aether_foundation::Platform::current();
    let resolved = resolve(&d, &platform, "https://libraries.minecraft.net/");
    assert!(!resolved.artifacts.is_empty());
    // Modern versions ship natives as rule-gated classpath artifacts
    // (name like "org.lwjgl:lwjgl:3.3.2:natives-linux"), not via "natives" maps.
    assert!(
        resolved.artifacts.iter().any(|l| l.rel_path.contains("natives-linux")),
        "natives-linux artifacts expected for a modern version on linux"
    );

    // Pick a small artifact that carries a sha1, download + verify it.
    let target = resolved
        .artifacts
        .iter()
        .find(|l| l.sha1.is_some())
        .expect("no hashed artifact found");
    let root = std::env::temp_dir().join(format!("aether-live-{}", std::process::id()));
    let paths = aether_foundation::AetherPaths::new(&root);
    let cfg = AetherConfig::default();
    let dl = Downloader::from_config(&cfg);
    let task = DownloadTask {
        label: target.name.clone(),
        url: target.url.clone(),
        dest: paths.libraries().join(&target.rel_path),
        sha1: target.sha1.clone(),
        sha256: None,
        expected_size: target.size,
    };
    let f = dl.fetch(&task).expect("real download failed");
    assert!(f.size > 0);
    assert!(task.dest.exists());
    let _ = std::fs::remove_dir_all(&root);
}
