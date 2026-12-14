//! # aether-world-manager
//!
//! World discovery, creation, deletion (soft), backup and rotation
//! (MTS-001 sections 2, 12: "Implement crash recovery and world backups").
//!
//! Worlds are directories under `<storage>/worlds/<id>/`. Metadata lives in
//! a sidecar `aether-world.json` we own; a directory containing
//! `level.dat` but no sidecar is recognized as an **imported vanilla world**
//! and gets a sidecar written on discovery — we never modify the vanilla
//! world format itself (P4), and the game engine owns everything inside the
//! world directory beyond our sidecar.

use aether_storage::{backup_dir, rotate_backups, unix_now, StorageError, StorageRoot};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SIDECAR_NAME: &str = "aether-world.json";
pub const LEVEL_DAT: &str = "level.dat";

#[derive(Debug, thiserror::Error)]
pub enum WorldError {
    #[error("world not found: {0}")]
    NotFound(String),
    #[error("invalid name: {0}")]
    InvalidName(String),
    #[error("storage: {0}")]
    Storage(#[from] StorageError),
    #[error("serde: {0}")]
    Serde(String),
    #[error("io: {0}")]
    Io(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode {
    Survival,
    Creative,
    Hardcore,
    Spectator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Wire: variant names ("Created", "Imported").
pub enum WorldSource {
    Created,
    Imported,
}

/// Metadata sidecar for one world. JSON is snake_case on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorldDescriptor {
    pub id: String,
    pub name: String,
    pub game_mode: GameMode,
    #[serde(default)]
    pub seed: Option<i64>,
    pub created_unix: u64,
    pub last_played_unix: u64,
    /// Directory size in bytes at last scan.
    pub size_bytes: u64,
    pub source: WorldSource,
    /// World format family; `java-vanilla` for level.dat worlds.
    pub format: String,
}

/// Directory-scanning registry + mutating operations.
pub struct WorldRegistry {
    worlds_dir: PathBuf,
    backups_dir: PathBuf,
    trash_dir: PathBuf,
}

impl WorldRegistry {
    pub fn open(root: &StorageRoot) -> Result<WorldRegistry, WorldError> {
        Ok(WorldRegistry {
            worlds_dir: root.worlds(),
            backups_dir: root.backups(),
            trash_dir: root.trash(),
        })
    }

    fn world_dir(&self, id: &str) -> PathBuf {
        self.worlds_dir.join(id)
    }

    fn sidecar_path(&self, id: &str) -> PathBuf {
        self.world_dir(id).join(SIDECAR_NAME)
    }

    /// List worlds, recognizing imported vanilla worlds (level.dat without
    /// a sidecar).
    pub fn scan(&self) -> Vec<WorldDescriptor> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.worlds_dir) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            if let Ok(Some(desc)) = self.load_or_adopt(&id, &path) {
                out.push(desc);
            }
        }
        out.sort_by(|a, b| b.last_played_unix.cmp(&a.last_played_unix));
        out
    }

    /// Load the sidecar, or adopt an imported vanilla world (level.dat
    /// present, sidecar missing). Returns `None` when the directory is
    /// neither (e.g. empty) — those are not listed.
    fn load_or_adopt(&self, id: &str, path: &Path) -> Result<Option<WorldDescriptor>, WorldError> {
        let sidecar = path.join(SIDECAR_NAME);
        if sidecar.is_file() {
            let text = fs::read_to_string(&sidecar)
                .map_err(|e| WorldError::Io(format!("read sidecar: {e}")))?;
            let desc: WorldDescriptor = serde_json::from_str(&text)
                .map_err(|e| WorldError::Serde(e.to_string()))?;
            // keep last-played ordering fresh even if the file is stale
            let mut desc = desc;
            desc.size_bytes = dir_size(path);
            Ok(Some(desc))
        } else if path.join(LEVEL_DAT).is_file() {
            // imported vanilla world: write our sidecar, never touch the rest
            let now = unix_now();
            let desc = WorldDescriptor {
                id: id.to_owned(),
                name: id.to_owned(),
                game_mode: GameMode::Survival,
                seed: None,
                created_unix: now,
                last_played_unix: 0,
                size_bytes: dir_size(path),
                source: WorldSource::Imported,
                format: "java-vanilla".into(),
            };
            let json = serde_json::to_string_pretty(&desc)
                .map_err(|e| WorldError::Serde(e.to_string()))?;
            aether_storage::atomic_write(&sidecar, json.as_bytes())?;
            Ok(Some(desc))
        } else {
            Ok(None)
        }
    }

    /// Create a new world. The engine creates the actual game data
    /// (`level.dat` and region files) on first play; we create the
    /// directory and the metadata sidecar and record the request.
    pub fn create(
        &self,
        name: &str,
        game_mode: GameMode,
        seed: Option<i64>,
    ) -> Result<WorldDescriptor, WorldError> {
        aether_storage::validate_name(&slugify_allow_empty(name))?;
        let id = unique_id(self, name);
        let dir = self.world_dir(&id);
        fs::create_dir_all(&dir).map_err(|e| WorldError::Io(format!("create world dir: {e}")))?;
        let now = unix_now();
        let desc = WorldDescriptor {
            id,
            name: name.trim().to_owned(),
            game_mode,
            seed,
            created_unix: now,
            last_played_unix: 0,
            size_bytes: 0,
            source: WorldSource::Created,
            format: "java-vanilla".into(),
        };
        self.write_sidecar(&desc)?;
        Ok(desc)
    }

    pub fn get(&self, id: &str) -> Result<WorldDescriptor, WorldError> {
        self.load_or_adopt(id, &self.world_dir(id))?
            .ok_or_else(|| WorldError::NotFound(id.to_owned()))
    }

    pub fn exists(&self, id: &str) -> bool {
        self.world_dir(id).join(SIDECAR_NAME).is_file()
            || self.world_dir(id).join(LEVEL_DAT).is_file()
    }

    /// Backup a world into `backups/<id>/<unix>/` with a verified manifest,
    /// then rotate to `keep` newest backups.
    pub fn backup(&self, id: &str, keep: usize) -> Result<PathBuf, WorldError> {
        let desc = self.get(id)?;
        let stamp = unix_now();
        let dst = self.backups_dir.join(id).join(stamp.to_string());
        backup_dir(&self.world_dir(&desc.id), &dst, &desc.id)?;
        let backups_root = self.backups_dir.join(id);
        rotate_backups(&backups_root, keep)?;
        Ok(dst)
    }

    /// List backups for a world (newest first).
    pub fn backups(&self, id: &str) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = fs::read_dir(self.backups_dir.join(id)) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    dirs.push(entry.path());
                }
            }
        }
        dirs.sort_by(|a, b| b.cmp(a));
        dirs.reverse();
        dirs
    }

    /// Soft delete: move the world directory into trash/ so nothing is
    /// unrecoverable by accident.
    pub fn delete(&self, id: &str) -> Result<PathBuf, WorldError> {
        let src = self.world_dir(id);
        if !src.exists() {
            return Err(WorldError::NotFound(id.to_owned()));
        }
        let dst = self.trash_dir.join(format!("{id}-{}", unix_now()));
        fs::rename(&src, &dst)
            .map_err(|e| WorldError::Io(format!("move to trash: {e}")))?;
        Ok(dst)
    }

    /// Record that a world was played (last_played timestamp).
    pub fn touch(&self, id: &str) -> Result<(), WorldError> {
        let mut desc = self.get(id)?;
        desc.last_played_unix = unix_now();
        self.write_sidecar(&desc)
    }

    fn write_sidecar(&self, desc: &WorldDescriptor) -> Result<(), WorldError> {
        let json = serde_json::to_string_pretty(desc)
            .map_err(|e| WorldError::Serde(e.to_string()))?;
        aether_storage::atomic_write(&self.sidecar_path(&desc.id), json.as_bytes())?;
        Ok(())
    }
}

fn dir_size(dir: &Path) -> u64 {
    aether_storage_dir_size(dir)
}

// small wrapper to keep the helper private in aether-storage
fn aether_storage_dir_size(dir: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total += aether_storage_dir_size(&entry.path());
                } else {
                    total += meta.len();
                }
            }
        }
    }
    total
}

fn slugify_allow_empty(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if ch == ' ' {
            out.push('-');
        }
    }
    out.chars().take(48).collect()
}

fn unique_id(registry: &WorldRegistry, name: &str) -> String {
    let base = slugify_allow_empty(name);
    let base = if base.is_empty() { "world".to_owned() } else { base };
    let mut candidate = base.clone();
    let mut n = 1;
    while registry.exists(&candidate) {
        n += 1;
        candidate = format!("{base}-{n}");
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> StorageRoot {
        let dir = std::env::temp_dir().join(format!("aether-world-tests-{tag}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        StorageRoot::open(&dir).unwrap()
    }

    #[test]
    fn create_scan_backup_delete_cycle() {
        let root = scratch("cycle");
        let reg = WorldRegistry::open(&root).unwrap();

        let world = reg.create("My World", GameMode::Creative, Some(1234)).unwrap();
        assert_eq!(world.name, "My World");
        assert_eq!(world.game_mode, GameMode::Creative);
        assert_eq!(world.seed, Some(1234));

        let listed = reg.scan();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, world.id);

        let backup = reg.backup(&world.id, 5).unwrap();
        assert!(backup.join("manifest.json").is_file());
        assert_eq!(aether_storage::verify_backup(&backup).unwrap(), 1);
        assert_eq!(reg.backups(&world.id).len(), 1);

        let trash = reg.delete(&world.id).unwrap();
        assert!(trash.is_dir());
        assert!(reg.scan().is_empty());
    }

    #[test]
    fn imported_vanilla_world_is_adopted_not_modified() {
        let root = scratch("import");
        let reg = WorldRegistry::open(&root).unwrap();
        let dir = root.worlds().join("imported-save");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(LEVEL_DAT), b"vanilla nbt data").unwrap();

        let listed = reg.scan();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].source, WorldSource::Imported);
        assert_eq!(listed[0].format, "java-vanilla");
        // vanilla data untouched:
        assert_eq!(
            fs::read(dir.join(LEVEL_DAT)).unwrap(),
            b"vanilla nbt data"
        );
        // sidecar added:
        assert!(dir.join(SIDECAR_NAME).is_file());
    }

    #[test]
    fn duplicate_names_get_unique_ids() {
        let root = scratch("dupes");
        let reg = WorldRegistry::open(&root).unwrap();
        let a = reg.create("Same", GameMode::Survival, None).unwrap();
        let b = reg.create("Same", GameMode::Survival, None).unwrap();
        assert_ne!(a.id, b.id);
    }

    #[test]
    fn backup_rotation_caps_history() {
        let root = scratch("rotation");
        let reg = WorldRegistry::open(&root).unwrap();
        let world = reg.create("rotate", GameMode::Survival, None).unwrap();
        // timestamps collide within the same second, so force distinct names
        for i in 0..3 {
            let dst = root.backups().join(&world.id).join((1000 + i).to_string());
            backup_dir(&root.worlds().join(&world.id), &dst, &world.id).unwrap();
        }
        rotate_backups(&root.backups().join(&world.id), 2).unwrap();
        assert_eq!(reg.backups(&world.id).len(), 2);
    }

    #[test]
    fn unknown_world_is_a_clean_error() {
        let root = scratch("missing");
        let reg = WorldRegistry::open(&root).unwrap();
        assert!(matches!(
            reg.get("nope"),
            Err(WorldError::NotFound(_))
        ));
    }
}
