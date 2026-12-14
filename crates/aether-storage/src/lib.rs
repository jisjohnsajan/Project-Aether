//! # aether-storage
//!
//! Local file storage for the application (MTS-001 section 10): an
//! application-managed directory layout, atomic writes, checksum-verified
//! backups with rotation, and path-safety validation so imported names can
//! never escape the storage root.
//!
//! The layout under the storage root:
//!
//! ```text
//! settings.toml            (owned by aether-settings)
//! worlds/<world>/          (owned by aether-world-manager)
//! backups/<world>/<ts>/    (backup_dir + manifest.json)
//! versions/               (owned by aether-version-manager)
//! mods/                    (future mod manager)
//! control-profiles/        (owned by aether-controls)
//! logs/                   (owned by aether-logging)
//! trash/                  (soft-delete staging)
//! ```

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("io: {0}")]
    Io(String),
    #[error("invalid name: {0}")]
    InvalidName(String),
    #[error("checksum mismatch for {path}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        path: String,
        expected: String,
        actual: String,
    },
}

impl From<std::io::Error> for StorageError {
    fn from(e: std::io::Error) -> Self {
        StorageError::Io(e.to_string())
    }
}

/// The application storage root and its well-known subdirectories.
#[derive(Debug, Clone)]
pub struct StorageRoot {
    root: PathBuf,
}

impl StorageRoot {
    pub fn open(root: impl AsRef<Path>) -> Result<StorageRoot, StorageError> {
        let root = root.as_ref().to_path_buf();
        for sub in [
            "worlds",
            "backups",
            "versions",
            "mods",
            "control-profiles",
            "logs",
            "trash",
        ] {
            fs::create_dir_all(root.join(sub))
                .map_err(|e| StorageError::Io(format!("create {}: {e}", sub)))?;
        }
        Ok(StorageRoot { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn worlds(&self) -> PathBuf {
        self.root.join("worlds")
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }
    pub fn control_profiles(&self) -> PathBuf {
        self.root.join("control-profiles")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn trash(&self) -> PathBuf {
        self.root.join("trash")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.toml")
    }

    /// Total bytes used under the root (non-fatal: 0 on errors).
    pub fn usage_bytes(&self) -> u64 {
        dir_size(&self.root).unwrap_or(0)
    }
}

fn dir_size(dir: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if meta.is_dir() {
            total += dir_size(&entry.path())?;
        } else {
            total += meta.len();
        }
    }
    Ok(total)
}

/// Validate a user-provided name before it is used as a path component:
/// rejects empty strings, path separators, `..`, control characters.
pub fn validate_name(name: &str) -> Result<(), StorageError> {
    if name.is_empty() {
        return Err(StorageError::InvalidName("empty".into()));
    }
    if name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return Err(StorageError::InvalidName(format!("path component: {name:?}")));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(StorageError::InvalidName("control characters".into()));
    }
    Ok(())
}

/// Atomic write: write to `path.tmp`, then rename over the target.
/// A crash mid-write never leaves a half-written settings file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| StorageError::Io(format!("write {}: {e}", tmp.display())))?;
    // fsync the temp file before rename for durability of metadata
    if let Ok(f) = fs::File::open(&tmp) {
        let _ = f.sync_all();
    }
    fs::rename(&tmp, path)
        .map_err(|e| StorageError::Io(format!("rename to {}: {e}", path.display())))?;
    Ok(())
}

/// SHA-256 of a file, lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, StorageError> {
    let mut f = fs::File::open(path)
        .map_err(|e| StorageError::Io(format!("open {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| StorageError::Io(format!("read {}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// SHA-256 of bytes (tests, verification of small downloads).
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// One entry of a backup manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BackupEntry {
    /// Path relative to the backup root.
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Written beside the data as `manifest.json` in every backup directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BackupManifest {
    pub world_id: String,
    /// Unix seconds at creation time.
    pub created_unix: u64,
    pub entries: Vec<BackupEntry>,
}

/// Copy a directory tree recursively into `dst` and record checksums with
/// paths relative to the backup root.
pub fn backup_dir(src: &Path, dst: &Path, world_id: &str) -> Result<BackupManifest, StorageError> {
    fs::create_dir_all(dst)
        .map_err(|e| StorageError::Io(format!("create {}: {e}", dst.display())))?;
    let mut entries = Vec::new();
    walk_copy(src, dst, "", &mut entries)?;
    let manifest = BackupManifest {
        world_id: world_id.to_owned(),
        created_unix: unix_now(),
        entries,
    };
    let manifest_path = dst.join("manifest.json");
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| StorageError::Io(e.to_string()))?;
    atomic_write(&manifest_path, json.as_bytes())?;
    Ok(manifest)
}

fn walk_copy(
    src: &Path,
    dst: &Path,
    prefix: &str,
    entries: &mut Vec<BackupEntry>,
) -> Result<(), StorageError> {
    for entry in fs::read_dir(src)
        .map_err(|e| StorageError::Io(format!("read {}: {e}", src.display())))?
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let from = entry.path();
        let to = dst.join(&name);
        if from.is_dir() {
            fs::create_dir_all(&to).map_err(|e| StorageError::Io(e.to_string()))?;
            walk_copy(&from, &to, &rel, entries)?;
        } else {
            fs::copy(&from, &to).map_err(|e| {
                StorageError::Io(format!("copy {} -> {}: {e}", from.display(), to.display()))
            })?;
            let sha = sha256_file(&from)?;
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            entries.push(BackupEntry {
                path: rel,
                sha256: sha,
                bytes,
            });
        }
    }
    Ok(())
}

/// Verify a backup directory against its manifest; returns the number of
/// files verified, or the first mismatch.
pub fn verify_backup(dir: &Path) -> Result<usize, StorageError> {
    let text = fs::read_to_string(dir.join("manifest.json"))
        .map_err(|e| StorageError::Io(format!("read manifest: {e}")))?;
    let manifest: BackupManifest = serde_json::from_str(&text)
        .map_err(|e| StorageError::Io(format!("parse manifest: {e}")))?;
    let mut verified = 0;
    for entry in &manifest.entries {
        let path = dir.join(&entry.path);
        let actual = sha256_file(&path)?;
        if actual != entry.sha256 {
            return Err(StorageError::ChecksumMismatch {
                path: entry.path.clone(),
                expected: entry.sha256.clone(),
                actual,
            });
        }
        verified += 1;
    }
    Ok(verified)
}

/// Rotate a directory of timestamped backup folders: keep the newest `keep`,
/// delete the rest. Never deletes anything when reading the directory fails.
pub fn rotate_backups(dir: &Path, keep: usize) -> Result<usize, StorageError> {
    let mut backups: Vec<(u64, PathBuf)> = Vec::new();
    for entry in fs::read_dir(dir)
        .map_err(|e| StorageError::Io(format!("read {}: {e}", dir.display())))?
    {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        let stamp = entry
            .file_name()
            .to_string_lossy()
            .parse::<u64>()
            .unwrap_or(0);
        backups.push((stamp, entry.path()));
    }
    backups.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
    let mut removed = 0;
    for (_, path) in backups.iter().skip(keep) {
        fs::remove_dir_all(path)
            .map_err(|e| StorageError::Io(format!("remove {}: {e}", path.display())))?;
        removed += 1;
    }
    Ok(removed)
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-storage-tests-{tag}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn storage_root_creates_layout() {
        let dir = scratch("layout");
        let root = StorageRoot::open(&dir).unwrap();
        assert!(root.worlds().is_dir());
        assert!(root.control_profiles().is_dir());
        assert!(root.trash().is_dir());
    }

    #[test]
    fn atomic_write_replaces_content() {
        let dir = scratch("atomic");
        let path = dir.join("settings.toml");
        atomic_write(&path, b"a=1").unwrap();
        atomic_write(&path, b"a=2").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "a=2");
        assert!(!path.with_extension("tmp").exists(), "no tmp residue");
    }

    #[test]
    fn names_are_path_safe() {
        assert!(validate_name("my world").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("../escape").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("\u{7}").is_err());
    }

    #[test]
    fn backup_records_checksums_and_verifies() {
        let dir = scratch("backup");
        let src = dir.join("world");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("level.dat"), b"level data").unwrap();
        fs::write(src.join("sub").join("x.txt"), b"hello").unwrap();

        let manifest = backup_dir(&src, &dir.join("backup-1"), "w1").unwrap();
        assert_eq!(manifest.entries.len(), 2);
        let count = verify_backup(&dir.join("backup-1")).unwrap();
        assert_eq!(count, 2);

        // corrupt one file -> checksum mismatch
        fs::write(dir.join("backup-1").join("level.dat"), b"tampered").unwrap();
        assert!(matches!(
            verify_backup(&dir.join("backup-1")),
            Err(StorageError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn rotation_keeps_newest() {
        let dir = scratch("rotate");
        fs::create_dir_all(dir.join("100")).unwrap();
        fs::create_dir_all(dir.join("200")).unwrap();
        fs::create_dir_all(dir.join("300")).unwrap();
        let removed = rotate_backups(&dir, 2).unwrap();
        assert_eq!(removed, 1);
        assert!(dir.join("300").is_dir());
        assert!(dir.join("200").is_dir());
        assert!(!dir.join("100").exists());
    }

    #[test]
    fn sha256_known_vector() {
        // sha256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // sha256("abc")
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
