//! # aether-version-manager
//!
//! Game version management (MTS-001 sections 10 and 2): version manifests,
//! checksum-verified downloads, install plans, and the gate that decides
//! which engine can run which version.
//!
//! Legitimacy rules baked into the design (section 10):
//! * files come from authorized Mojang distribution endpoints, verified
//!   against official checksums (SHA-1 for piston-meta entries);
//! * nothing is bundled or redistributed — the app only ever downloads
//!   what the signed-in account is entitled to, or prepares from the
//!   user's own installation (the Horizon `horizon-prepare` flow);
//! * no proprietary file ever lands in the repository (enforced by
//!   `.gitignore` and review).
//!
//! Network I/O is deliberately *not* in this crate: [`ManifestSource`] is
//! injected (in-memory for tests, HTTP via the platform layer in the
//! application). Keeps the logic pure and testable (P6).

use aether_api::EngineId;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum VersionError {
    #[error("version not found in manifest: {0}")]
    UnknownVersion(String),
    #[error("checksum mismatch for {0}")]
    ChecksumMismatch(String),
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),
    #[error("io: {0}")]
    Io(String),
}

/// The version kinds Mojang's piston-meta manifests distinguish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VersionKind {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
}

/// One entry of a version manifest. Field names match the official JSON
/// (`id`, `type`, `url`, `sha1`, `size`, `released`) so real manifests
/// deserialize directly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionKind,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    #[serde(default)]
    pub released: Option<String>,
}

/// A version manifest (`version_manifest_v2.json` shape: `latest`,
/// `versions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionManifest {
    #[serde(rename = "latest")]
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestVersions {
    #[serde(rename = "release")]
    pub release: String,
    #[serde(rename = "snapshot")]
    pub snapshot: String,
}

impl VersionManifest {
    pub fn find(&self, id: &str) -> Option<&VersionEntry> {
        self.versions.iter().find(|v| v.id == id)
    }
}

/// Source of manifests and files. Production implementations live in the
/// application layer (OkHttp on Android, URLSession on iOS, or reqwest on
/// desktop); tests inject [`InMemorySource`].
pub trait ManifestSource {
    fn fetch_manifest(&self) -> Result<VersionManifest, VersionError>;
    fn fetch_file(&self, entry: &VersionEntry) -> Result<Vec<u8>, VersionError>;
}

/// In-memory source for tests and dry runs.
pub struct InMemorySource {
    pub manifest: VersionManifest,
    pub files: Vec<(String, Vec<u8>)>,
}

impl ManifestSource for InMemorySource {
    fn fetch_manifest(&self) -> Result<VersionManifest, VersionError> {
        Ok(self.manifest.clone())
    }

    fn fetch_file(&self, entry: &VersionEntry) -> Result<Vec<u8>, VersionError> {
        for (id, bytes) in &self.files {
            if id == &entry.id {
                return Ok(bytes.clone());
            }
        }
        Err(VersionError::UnknownVersion(entry.id.clone()))
    }
}

/// Steps of a version installation. Deliberately explicit so the UI can
/// render real progress (and stop at real failures) instead of fake bars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum InstallStep {
    FetchManifest,
    Download { id: String, url: String, sha1: Option<String>, size: Option<u64> },
    Verify { id: String, sha1: String },
    /// Engine-side preparation (Horizon's `horizon-prepare` on the native
    /// path; class-file probing on the Java research path).
    Prepare { id: String, tool: String },
    Finalize { id: String },
}

/// Which engines can run a given version. Sourced from audits, not guesses:
/// Horizon reimplements Minecraft Java 26.3, so the native engine supports
/// exactly `26.3` today; the JVM track has no supported version yet.
pub fn engine_support(version_id: &str) -> Vec<EngineId> {
    match version_id {
        "26.3" => vec![EngineId::Native],
        _ => vec![],
    }
}

/// Build the install plan for `version_id` given a fetched manifest.
pub fn build_install_plan(
    manifest: &VersionManifest,
    version_id: &str,
) -> Result<Vec<InstallStep>, VersionError> {
    let entry = manifest
        .find(version_id)
        .ok_or_else(|| VersionError::UnknownVersion(version_id.to_owned()))?;
    Ok(vec![
        InstallStep::FetchManifest,
        InstallStep::Download {
            id: entry.id.clone(),
            url: entry.url.clone(),
            sha1: entry.sha1.clone(),
            size: entry.size,
        },
        InstallStep::Verify {
            id: entry.id.clone(),
            sha1: entry
                .sha1
                .clone()
                .unwrap_or_else(|| "no-official-checksum".into()),
        },
        InstallStep::Prepare {
            id: entry.id.clone(),
            tool: "horizon-prepare".into(),
        },
        InstallStep::Finalize { id: entry.id.clone() },
    ])
}

/// Verify a downloaded blob against a SHA-1 hex digest (the checksum
/// algorithm Mojang's manifest uses).
pub fn verify_sha1(bytes: &[u8], expected_hex: &str) -> Result<(), VersionError> {
    let digest = {
        let mut hasher = Sha1::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    };
    if digest.eq_ignore_ascii_case(expected_hex) {
        Ok(())
    } else {
        Err(VersionError::ChecksumMismatch(format!(
            "expected {expected_hex}, computed {digest}"
        )))
    }
}

/// Where a version's files live once installed:
/// `<storage>/versions/<id>/`.
pub fn version_dir(versions_root: &std::path::Path, version_id: &str) -> PathBuf {
    versions_root.join(version_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> VersionManifest {
        VersionManifest {
            latest: LatestVersions {
                release: "26.3".into(),
                snapshot: "26.4-snapshot-1".into(),
            },
            versions: vec![
                VersionEntry {
                    id: "26.3".into(),
                    kind: VersionKind::Release,
                    url: "https://piston-meta.example/26.3/client.jar".into(),
                    sha1: Some("4a1e9d1b2f9d0a4f2a1c0a1d1e2f3a4b5c6d7e8f".into()),
                    size: Some(25_000_000),
                    released: Some("2026-09-15".into()),
                },
                VersionEntry {
                    id: "26.4-snapshot-1".into(),
                    kind: VersionKind::Snapshot,
                    url: "https://piston-meta.example/26.4/client.jar".into(),
                    sha1: None,
                    size: None,
                    released: None,
                },
            ],
        }
    }

    #[test]
    fn plan_for_supported_version() {
        let m = manifest();
        let plan = build_install_plan(&m, "26.3").unwrap();
        assert_eq!(plan.len(), 5);
        assert!(matches!(plan[1], InstallStep::Download { .. }));
        assert!(matches!(plan[2], InstallStep::Verify { .. }));
        assert!(matches!(plan[3], InstallStep::Prepare { ref tool, .. } if tool == "horizon-prepare"));
        assert!(build_install_plan(&m, "1.2.5").is_err());
    }

    #[test]
    fn engine_support_gate_is_audit_backed() {
        assert_eq!(engine_support("26.3"), vec![EngineId::Native]);
        assert!(engine_support("26.4-snapshot-1").is_empty());
        assert!(engine_support("1.20.4").is_empty());
    }

    #[test]
    fn sha1_verification() {
        // sha1("abc") = a9993e364706816aba3e25717850c26c9cd0d89d
        assert!(verify_sha1(b"abc", "a9993e364706816aba3e25717850c26c9cd0d89d").is_ok());
        assert!(verify_sha1(b"abd", "a9993e364706816aba3e25717850c26c9cd0d89d").is_err());
    }

    #[test]
    fn manifest_json_parses_official_shape() {
        let json = r#"{
            "latest": {"release":"26.3","snapshot":"26.4-snapshot-1"},
            "versions": [
                {"id":"26.3","type":"release","url":"https://x/26.3.json",
                 "sha1":"4a1e9d1b2f9d0a4f2a1c0a1d1e2f3a4b5c6d7e8f",
                 "size":25000000,"released":"2026-09-15"}
            ]
        }"#;
        let m: VersionManifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.latest.release, "26.3");
        assert_eq!(m.versions[0].kind, VersionKind::Release);
        assert!(m.find("26.3").is_some());
    }

    #[test]
    fn in_memory_source_round_trip() {
        let src = InMemorySource {
            manifest: manifest(),
            files: vec![("26.3".into(), b"jar bytes".to_vec())],
        };
        let m = src.fetch_manifest().unwrap();
        let entry = m.find("26.3").unwrap();
        let bytes = src.fetch_file(entry).unwrap();
        assert_eq!(bytes, b"jar bytes");
    }
}
