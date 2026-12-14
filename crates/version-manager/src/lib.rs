//! version-manager — the installation pipeline for a Minecraft version:
//! metadata -> library resolution -> verified downloads -> native extraction
//! -> client jar -> asset index (optional objects) -> persisted state.

use aether_foundation::{AetherConfig, AetherError, AetherPaths, Platform, Result};
use download_manager::{DownloadTask, Downloader};
use library_manager::{build_classpath, extract_natives, resolve};
use metadata::{AssetIndex, VersionDetail, VersionManifest};
use runtime_manager::requirement_for;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct PrepareOptions {
    pub include_client: bool,
    pub include_assets: bool,
    pub platform: Platform,
}

impl Default for PrepareOptions {
    fn default() -> Self {
        PrepareOptions { include_client: true, include_assets: false, platform: Platform::current() }
    }
}

/// Persisted per-version install state (`versions/<id>/state.json`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstallState {
    pub version_id: String,
    pub java_component: Option<String>,
    pub java_major: Option<u32>,
    pub libraries_verified: usize,
    pub natives_libs: usize,
    pub natives_files: u32,
    pub client_sha1: Option<String>,
    pub assets_installed: Option<usize>,
    pub prepared_at_unix: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PrepareReport {
    pub version_id: String,
    pub libraries: usize,
    pub natives_libs: usize,
    pub natives_files: u32,
    pub skipped: usize,
    pub downloaded_bytes: u64,
    pub failures: Vec<String>,
    pub client_jar: Option<PathBuf>,
    pub client_sha1: Option<String>,
    pub natives_dir: Option<PathBuf>,
    pub classpath: Option<String>,
    pub java_required: Option<(String, u32)>,
    pub assets_index: Option<String>,
    pub assets_installed: Option<usize>,
}

/// Cache a version detail locally, or fetch (and cache) it from the manifest.
pub fn load_or_fetch_detail(
    paths: &AetherPaths,
    manifest: &VersionManifest,
    version_id: &str,
    timeout_secs: u64,
) -> Result<VersionDetail> {
    let cached = paths.version_json(version_id);
    if cached.exists() {
        if let Ok(d) = VersionDetail::load_file(&cached) {
            return Ok(d);
        }
    }
    let entry = manifest
        .find(version_id)
        .ok_or_else(|| AetherError::VersionNotFound(version_id.to_string()))?;
    let d = VersionDetail::fetch(&entry.url, timeout_secs)?;
    d.save_file(&cached)?;
    Ok(d)
}

fn asset_tasks(paths: &AetherPaths, index: &AssetIndex, resources_base: &str) -> Vec<DownloadTask> {
    let mut v = Vec::new();
    for (name, obj) in &index.objects {
        let hash = &obj.hash;
        if hash.len() < 2 {
            continue;
        }
        let url = format!("{}/{}/{}", resources_base.trim_end_matches('/'), &hash[..2], hash);
        v.push(DownloadTask {
            label: name.clone(),
            url,
            dest: paths.asset_object(hash),
            sha1: Some(hash.clone()),
            sha256: None,
            expected_size: Some(obj.size),
        });
    }
    v
}

/// Prepare a version end-to-end. Failures are collected (not fatal) so a
/// report always shows exactly what succeeded and what did not.
pub fn prepare(
    paths: &AetherPaths,
    detail: &VersionDetail,
    cfg: &AetherConfig,
    opts: &PrepareOptions,
) -> Result<PrepareReport> {
    paths.ensure()?;
    let dl = Downloader::from_config(cfg);
    let mut report = PrepareReport {
        version_id: detail.id.clone(),
        java_required: Some({
            let r = requirement_for(detail);
            (r.component, r.major)
        }),
        ..Default::default()
    };

    // 1. Resolve libraries for the target platform.
    let resolved = resolve(detail, &opts.platform, &cfg.libraries_fallback_url);
    report.libraries = resolved.artifacts.len();
    report.natives_libs = resolved.natives.len();
    report.skipped = resolved.skipped.len();

    // 2. Verified download of artifacts + native jars.
    let tasks = library_manager::download_tasks(paths, &resolved)?;
    let results = dl.download_all(&tasks, cfg.parallel_downloads);
    for r in results {
        match r {
            Ok(f) => report.downloaded_bytes += f.size,
            Err(e) => report.failures.push(e.to_string()),
        }
    }

    // 3. Extract natives from every native jar that downloaded successfully.
    let natives_dir = paths.natives_dir(&detail.id);
    let mut extracted_files = 0u32;
    for nl in &resolved.natives {
        let jar = paths.libraries().join(&nl.rel_path);
        if !jar.exists() {
            continue;
        }
        match extract_natives(&jar, &natives_dir, &nl.extract_exclude) {
            Ok(n) => extracted_files += n,
            Err(e) => report.failures.push(format!("natives {}: {e}", nl.name)),
        }
    }
    report.natives_files = extracted_files;
    report.natives_dir = if resolved.natives.is_empty() { None } else { Some(natives_dir) };

    // 4. Client jar (the original, unmodified game).
    if opts.include_client {
        match detail.client_download() {
            Some(cd) => {
                let dest = paths.version_jar(&detail.id);
                let task = DownloadTask {
                    label: format!("client {}", detail.id),
                    url: cd.url.clone(),
                    dest: dest.clone(),
                    sha1: cd.sha1.clone(),
                    sha256: None,
                    expected_size: cd.size,
                };
                match dl.fetch(&task) {
                    Ok(f) => {
                        report.downloaded_bytes += f.size;
                        report.client_sha1 = cd.sha1.clone();
                        report.client_jar = Some(dest);
                    }
                    Err(e) => report.failures.push(format!("client: {e}")),
                }
            }
            None => report.failures.push("version metadata has no client download".into()),
        }
    }

    // 5. Asset index (+ objects when requested).
    if let Some(ai) = &detail.assetIndex {
        report.assets_index = Some(ai.id.clone());
        let idx_task = DownloadTask {
            label: format!("asset-index {}", ai.id),
            url: ai.url.clone(),
            dest: paths.asset_index(&ai.id),
            sha1: ai.sha1.clone(),
            sha256: None,
            expected_size: ai.size,
        };
        match dl.fetch(&idx_task) {
            Ok(_) => {}
            Err(e) => report.failures.push(format!("asset index: {e}")),
        }
        if opts.include_assets {
            if let Ok(index) = AssetIndex::load_file(&paths.asset_index(&ai.id)) {
                let tasks = asset_tasks(paths, &index, &cfg.resources_url);
                let results = dl.download_all(&tasks, cfg.parallel_downloads);
                let mut ok = 0usize;
                for r in results {
                    match r {
                        Ok(f) => {
                            ok += 1;
                            report.downloaded_bytes += f.size;
                        }
                        Err(e) => report.failures.push(e.to_string()),
                    }
                }
                report.assets_installed = Some(ok);
            }
        }
    }

    // 6. Classpath (valid once the client jar step succeeded).
    report.classpath = Some(build_classpath(paths, &resolved, &paths.version_jar(&detail.id)));

    // 7. Persist state + cache detail.
    let state = InstallState {
        version_id: detail.id.clone(),
        java_component: report.java_required.as_ref().map(|(c, _)| c.clone()),
        java_major: report.java_required.as_ref().map(|(_, m)| *m),
        libraries_verified: report.libraries,
        natives_libs: report.natives_libs,
        natives_files: extracted_files,
        client_sha1: report.client_sha1.clone(),
        assets_installed: report.assets_installed,
        prepared_at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    let state_path = paths.version_dir(&detail.id).join("state.json");
    fs::create_dir_all(paths.version_dir(&detail.id))?;
    fs::write(&state_path, serde_json::to_vec_pretty(&state)?)?;
    detail.save_file(&paths.version_json(&detail.id))?;

    Ok(report)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_tasks_map_hashes_to_object_paths() {
        let root = std::env::temp_dir().join(format!("assets-{}", std::process::id()));
        let paths = AetherPaths::new(&root);
        let index: AssetIndex = serde_json::from_str(
            r#"{
                "objects": {
                    "minecraft/sounds/random/click.ogg": { "hash": "0123456789abcdef0123456789abcdef01234567", "size": 3278 },
                    "minecraft/textures/block/stone.png": { "hash": "89abcdef0123456789abcdef0123456701234567", "size": 800 }
                }
            }"#,
        )
        .unwrap();
        let tasks = asset_tasks(&paths, &index, "https://resources.download.minecraft.net/");
        assert_eq!(tasks.len(), 2);
        let t = tasks.iter().find(|t| t.label.contains("click.ogg")).unwrap();
        assert_eq!(
            t.url,
            "https://resources.download.minecraft.net/01/0123456789abcdef0123456789abcdef01234567"
        );
        assert!(t.dest.ends_with("objects/01/0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(t.sha1.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(t.expected_size, Some(3278));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn state_roundtrip() {
        let s = InstallState {
            version_id: "1.20.4".into(),
            java_component: Some("java-runtime-delta".into()),
            java_major: Some(17),
            libraries_verified: 42,
            natives_libs: 3,
            natives_files: 40,
            client_sha1: Some("cc".into()),
            assets_installed: None,
            prepared_at_unix: 1700000000,
        };
        let json = serde_json::to_string(&s).unwrap();
        let back: InstallState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.version_id, "1.20.4");
        assert_eq!(back.java_major, Some(17));
    }
}
