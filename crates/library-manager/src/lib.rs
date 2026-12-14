//! library-manager — library resolution (rule evaluation, natives selection),
//! verified native extraction with path-traversal protection, and classpath
//! construction for the original, unmodified game JARs.

use aether_foundation::{AetherError, AetherPaths, Platform, Result};
use download_manager::{safe_join, DownloadTask};
use metadata::{evaluate_rules, maven_relative_path, VersionDetail};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

// ---------------------------------------------------------------------------
// Resolution
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibKind {
    /// Classpath jar.
    Artifact,
    /// Native jar for the target platform (extracted into the natives dir).
    Native,
}

#[derive(Debug, Clone)]
pub struct ResolvedLib {
    /// Maven name of the owning library.
    pub name: String,
    pub rel_path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub kind: LibKind,
    pub classifier: Option<String>,
    /// Extract-exclusion prefixes (e.g. META-INF/) for native jars.
    pub extract_exclude: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ResolvedLibraries {
    pub artifacts: Vec<ResolvedLib>,
    pub natives: Vec<ResolvedLib>,
    /// Names skipped due to rule evaluation.
    pub skipped: Vec<String>,
}

/// Resolve all libraries of a version for a target platform.
/// `fallback_base` is the maven repository base for old metadata without
/// full download descriptors.
pub fn resolve(detail: &VersionDetail, platform: &Platform, fallback_base: &str) -> ResolvedLibraries {
    let mut out = ResolvedLibraries::default();
    let no_features: HashMap<String, bool> = HashMap::new();

    for lib in &detail.libraries {
        if let Some(rules) = &lib.rules {
            if !evaluate_rules(rules, platform, &no_features) {
                out.skipped.push(lib.name.clone());
                continue;
            }
        }
        let default_exclude = || vec!["META-INF/".to_string()];
        let exclude = lib
            .extract
            .as_ref()
            .map(|e| e.exclude.clone())
            .unwrap_or_else(default_exclude);

        // Main artifact
        let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        match artifact {
            Some(a) if !a.path.is_empty() && !a.url.is_empty() => {
                out.artifacts.push(ResolvedLib {
                    name: lib.name.clone(),
                    rel_path: a.path.clone(),
                    url: a.url.clone(),
                    sha1: a.sha1.clone(),
                    size: a.size,
                    kind: LibKind::Artifact,
                    classifier: None,
                    extract_exclude: exclude.clone(),
                });
            }
            // A downloads block WITHOUT an artifact entry means a natives-only
            // library (e.g. net.java.jinput:jinput-platform) — no classpath jar
            // exists, only classifier jars; do not synthesize a 404 URL.
            _ if lib.downloads.is_some() => {}
            // Old metadata (or stripped downloads block): maven fallback.
            _ => {
                match maven_relative_path(&lib.name, None) {
                    Ok(path) => {
                        let base = lib
                            .url
                            .clone()
                            .unwrap_or_else(|| fallback_base.to_string());
                        let url = format!("{}/{}", base.trim_end_matches('/'), path);
                        out.artifacts.push(ResolvedLib {
                            name: lib.name.clone(),
                            rel_path: path,
                            url,
                            sha1: None,
                            size: None,
                            kind: LibKind::Artifact,
                            classifier: None,
                            extract_exclude: exclude.clone(),
                        });
                    }
                    Err(_) => out.skipped.push(format!("{} (bad maven coordinate)", lib.name)),
                }
            }
        }

        // Natives for this platform (os name -> classifier).
        if let Some(natives) = &lib.natives {
            if let Some(classifier) = natives.get(platform.mojang_os()) {
                let classifier = classifier.as_str();
                let entry = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(classifier));
                match entry {
                    Some(a) if !a.url.is_empty() => {
                        out.natives.push(ResolvedLib {
                            name: lib.name.clone(),
                            rel_path: a.path.clone(),
                            url: a.url.clone(),
                            sha1: a.sha1.clone(),
                            size: a.size,
                            kind: LibKind::Native,
                            classifier: Some(classifier.to_string()),
                            extract_exclude: exclude,
                        });
                    }
                    _ => match maven_relative_path(&lib.name, Some(classifier)) {
                        Ok(path) => {
                            let base = lib
                                .url
                                .clone()
                                .unwrap_or_else(|| fallback_base.to_string());
                            let url = format!("{}/{}", base.trim_end_matches('/'), path);
                            out.natives.push(ResolvedLib {
                                name: lib.name.clone(),
                                rel_path: path,
                                url,
                                sha1: None,
                                size: None,
                                kind: LibKind::Native,
                                classifier: Some(classifier.to_string()),
                                extract_exclude: vec!["META-INF/".to_string()],
                            });
                        }
                        Err(_) => out.skipped.push(format!(
                            "{} (bad natives coordinate for {})",
                            lib.name, classifier
                        )),
                    },
                }
            }
        }
    }
    out
}

/// Build verified download tasks for all resolved libraries.
pub fn download_tasks(paths: &AetherPaths, resolved: &ResolvedLibraries) -> Result<Vec<DownloadTask>> {
    let mut tasks = Vec::new();
    for l in resolved.artifacts.iter().chain(resolved.natives.iter()) {
        let dest = safe_join(&paths.libraries(), &l.rel_path)?;
        tasks.push(DownloadTask {
            label: l.name.clone(),
            url: l.url.clone(),
            dest,
            sha1: l.sha1.clone(),
            sha256: None,
            expected_size: l.size,
        });
    }
    Ok(tasks)
}

// ---------------------------------------------------------------------------
// Native extraction (with traversal protection)
// ---------------------------------------------------------------------------

/// Extract a natives jar into `dest`, applying exclude prefixes.
/// Entry names are sanitized via `enclosed_name()` (path traversal is dropped,
/// never written). Returns the number of files extracted.
pub fn extract_natives(jar: &Path, dest: &Path, exclude: &[String]) -> Result<u32> {
    let file = File::open(jar)?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| AetherError::Archive(format!("open {}: {e}", jar.display())))?;
    fs::create_dir_all(dest)?;
    let mut extracted = 0u32;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AetherError::Archive(format!("read entry {i}: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        // enclosed_name() -> Some only for names that stay inside the archive root.
        if let Some(rel) = entry.enclosed_name() {
            let rel_str = rel.to_string_lossy().to_string();
            if exclude.iter().any(|p| rel_str.starts_with(p.as_str())) {
                continue;
            }
            let out_path = dest.join(&rel);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&out_path)?;
            io::copy(&mut entry, &mut out)?;
            extracted += 1;
        }
    }
    Ok(extracted)
}

// ---------------------------------------------------------------------------
// Classpath
// ---------------------------------------------------------------------------

pub fn classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

/// Build the game classpath: library jars in stable order, client jar last.
pub fn build_classpath(paths: &AetherPaths, resolved: &ResolvedLibraries, client_jar: &Path) -> String {
    let mut entries: Vec<PathBuf> = resolved
        .artifacts
        .iter()
        .map(|l| paths.libraries().join(&l.rel_path))
        .collect();
    entries.push(client_jar.to_path_buf());
    let sep = classpath_separator();
    entries
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<String>>()
        .join(sep)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use metadata::VersionDetail;

    fn detail_from(json: &str) -> VersionDetail {
        serde_json::from_str(json).unwrap()
    }

    const OLD_JSON: &str = r#"{
        "id": "old-fixture",
        "minecraftArguments": "--username ${auth_player_name}",
        "mainClass": "net.minecraft.client.main.Main",
        "libraries": [
            { "name": "com.mojang:brigadier:1.0.17",
              "downloads": { "artifact": { "path": "com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar",
                  "url": "https://libraries.minecraft.net/com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar",
                  "sha1": "aaa", "size": 1 } } },
            { "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
              "natives": { "linux": "natives-linux", "windows": "natives-windows" },
              "downloads": {
                  "artifact": { "path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4.jar",
                      "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4.jar",
                      "sha1": "abc", "size": 5 },
                  "classifiers": {
                  "natives-linux": { "path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar",
                      "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar",
                      "sha1": "bbb", "size": 2 } } },
              "extract": { "exclude": ["META-INF/"] } },
            { "name": "net.java.jinput:jinput-platform:2.0.5",
              "natives": { "linux": "natives-linux" },
              "downloads": { "classifiers": {
                  "natives-linux": { "path": "net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-linux.jar",
                      "url": "https://libraries.minecraft.net/net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-linux.jar",
                      "sha1": "ddd", "size": 3 } } } },
            { "name": "tv.twitch:twitch-platform:5.16",
              "rules": [ { "action": "allow", "os": { "name": "windows" } } ] }
        ]
    }"#;

    #[test]
    fn resolve_for_linux() {
        let d = detail_from(OLD_JSON);
        let linux = Platform { os: aether_foundation::OsName::Linux, arch: aether_foundation::Arch::X86_64 };
        let r = resolve(&d, &linux, "https://libraries.minecraft.net/");
        // brigadier + lwjgl-platform (artifact present); jinput-platform is
        // natives-only -> NO artifact may be synthesized for it (the 404 bug).
        assert_eq!(r.artifacts.len(), 2);
        assert!(!r.artifacts.iter().any(|l| l.name.contains("jinput-platform")));
        assert_eq!(r.natives.len(), 2);
        assert!(r.natives.iter().any(|n| n.sha1.as_deref() == Some("bbb")));
        assert!(r.natives.iter().any(|n| n.sha1.as_deref() == Some("ddd")));
        assert_eq!(r.skipped, vec!["tv.twitch:twitch-platform:5.16".to_string()]);
        let lwjgl_artifact = r.artifacts.iter().find(|l| l.name.contains("lwjgl-platform")).unwrap();
        assert!(lwjgl_artifact.sha1.is_some());
    }

    #[test]
    fn resolve_for_windows_uses_fallback_native() {
        let d = detail_from(OLD_JSON);
        let win = Platform { os: aether_foundation::OsName::Windows, arch: aether_foundation::Arch::X86_64 };
        let r = resolve(&d, &win, "https://libraries.minecraft.net/");
        // no natives-windows classifier entries in the fixture -> maven fallback;
        // jinput-platform's natives map is linux-only, so it yields nothing here
        assert_eq!(r.natives.len(), 1);
        assert!(r.natives.iter().all(|n| n.sha1.is_none()));
        assert!(r.natives.iter().any(|n| n.url.ends_with("lwjgl-platform-2.9.4-natives-windows.jar")));
        assert_eq!(r.skipped.len(), 0); // twitch now allowed on windows
    }

    #[test]
    fn download_tasks_use_safe_paths() {
        let d = detail_from(OLD_JSON);
        let linux = Platform { os: aether_foundation::OsName::Linux, arch: aether_foundation::Arch::X86_64 };
        let r = resolve(&d, &linux, "https://libraries.minecraft.net/");
        let root = std::env::temp_dir().join(format!("lib-tasks-{}", std::process::id()));
        let paths = AetherPaths::new(&root);
        let tasks = download_tasks(&paths, &r).unwrap();
        assert_eq!(tasks.len(), 4); // 2 artifacts + 2 natives
        assert!(tasks[0].dest.ends_with("brigadier-1.0.17.jar"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn extract_natives_filters_and_sanitizes() {
        let root = std::env::temp_dir().join(format!("natives-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let jar = root.join("fake-natives.jar");

        use std::io::Write;
        use zip::write::SimpleFileOptions;
        let f = File::create(&jar).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        w.start_file("org/lwjgl/liblwjgl.so", opts).unwrap();
        w.write_all(b"ELF-BYTES").unwrap();
        w.start_file("META-INF/MANIFEST.MF", opts).unwrap();
        w.write_all(b"manifest").unwrap();
        w.start_file("../evil.txt", opts).unwrap();
        w.write_all(b"traversal").unwrap();
        w.finish().unwrap();

        let dest = root.join("natives-out");
        let n = extract_natives(&jar, &dest, &["META-INF/".to_string()]).unwrap();
        assert_eq!(n, 1); // only the .so; META-INF excluded, ../evil dropped
        assert!(dest.join("org/lwjgl/liblwjgl.so").exists());
        assert!(!dest.join("evil.txt").exists());
        assert!(!dest.join("../evil.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn classpath_ends_with_client() {
        let d = detail_from(OLD_JSON);
        let linux = Platform { os: aether_foundation::OsName::Linux, arch: aether_foundation::Arch::X86_64 };
        let r = resolve(&d, &linux, "https://libraries.minecraft.net/");
        let root = std::env::temp_dir().join(format!("cp-{}", std::process::id()));
        let paths = AetherPaths::new(&root);
        let client = paths.version_jar("old-fixture");
        let cp = build_classpath(&paths, &r, &client);
        assert!(cp.ends_with("old-fixture.jar"));
        assert_eq!(cp.matches(':').count(), 2); // 2 libs + client => 2 separators
        let _ = fs::remove_dir_all(&root);
    }
}
