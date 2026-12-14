//! # aether-controls
//!
//! The customizable touchscreen control system (MTS-001 section 8):
//! movable, resizable, translucent buttons; stick or D-pad movement;
//! handedness; multiple named profiles; reset to defaults.
//!
//! All coordinates are normalized (0.0–1.0 of the playable viewport, origin
//! top-left) so one profile works on every screen. Validation rejects
//! out-of-range or overlapping elements *before* a profile is saved, so a
//! malformed layout can never crash or brick a session (P6: documented,
//! independently testable API).

mod model;
mod validate;

pub use model::{ButtonSpec, ControlProfile, Handedness, JoystickSpec, Shape};
pub use validate::{validate, ControlsError, REQUIRED_ACTIONS};

use std::path::{Path, PathBuf};

/// Filesystem store for control profiles: one TOML file per profile inside
/// a directory (typically `<storage>/control-profiles/`).
pub struct ControlProfileStore {
    dir: PathBuf,
}

impl ControlProfileStore {
    pub fn open(dir: impl AsRef<Path>) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir.as_ref())?;
        Ok(ControlProfileStore {
            dir: dir.as_ref().to_path_buf(),
        })
    }

    fn path_for(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}.toml", slugify(name)))
    }

    pub fn list(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if entry.path().extension().is_some_and(|e| e == "toml") {
                    if let Some(stem) = entry.path().file_stem().and_then(|s| s.to_str()) {
                        names.push(stem.to_owned());
                    }
                }
            }
        }
        names.sort();
        names
    }

    pub fn load(&self, name: &str) -> Result<ControlProfile, ControlsError> {
        let path = self.path_for(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| ControlsError::Io(format!("read {}: {e}", path.display())))?;
        let profile: ControlProfile = toml::from_str(&text)?;
        validate(&profile)?;
        Ok(profile)
    }

    pub fn save(&self, profile: &ControlProfile) -> Result<(), ControlsError> {
        validate(profile)?;
        let text = toml::to_string_pretty(profile)?;
        let path = self.path_for(&profile.name);
        std::fs::write(&path, text)
            .map_err(|e| ControlsError::Io(format!("write {}: {e}", path.display())))?;
        Ok(())
    }

    /// Reset one profile by deleting its file; the caller falls back to
    /// [`ControlProfile::default_profile`] (or `default_left_handed`).
    pub fn reset(&self, name: &str) -> Result<(), ControlsError> {
        let path = self.path_for(name);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ControlsError::Io(format!("remove {}: {e}", path.display()))),
        }
    }
}

/// Turn an arbitrary profile name into a safe file stem.
pub fn slugify(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if ch == ' ' {
            out.push('-');
        }
    }
    if out.is_empty() {
        out.push_str("profile");
    }
    out.chars().take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_api::PlayerAction;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-controls-tests-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_profile_validates_and_round_trips() {
        let mut p = ControlProfile::default_profile();
        validate(&p).unwrap();

        let dir = scratch("roundtrip");
        let store = ControlProfileStore::open(&dir).unwrap();
        store.save(&p).unwrap();
        let loaded = store.load(&p.name).unwrap();
        assert_eq!(loaded, p);

        store.reset(&p.name).unwrap();
        assert!(store.list().is_empty());
    }

    #[test]
    fn overlapping_buttons_are_rejected() {
        let mut p = ControlProfile::default_profile();
        let first = p.buttons[0].clone();
        p.buttons.push(ButtonSpec {
            action: PlayerAction::Sprint,
            x: first.x,
            y: first.y,
            size: first.size,
            opacity: 0.8,
            shape: crate::model::Shape::Circle,
            label: None,
        });
        assert!(matches!(
            validate(&p),
            Err(ControlsError::Overlap { .. })
        ));
    }

    #[test]
    fn out_of_range_coordinates_are_rejected() {
        let mut p = ControlProfile::default_profile();
        p.buttons[0].x = 1.5;
        assert!(matches!(
            validate(&p),
            Err(ControlsError::OutOfRange { .. })
        ));
    }

    #[test]
    fn left_handed_default_is_the_mirror() {
        let right = ControlProfile::default_profile();
        let left = ControlProfile::default_left_handed();
        assert_eq!(left.handedness, Handedness::Left);
        assert!((left.joystick.x + right.joystick.x - 1.0).abs() < 1e-6);
        for (l, r) in left.buttons.iter().zip(right.buttons.iter()) {
            assert!((l.x + r.x - 1.0).abs() < 1e-6, "buttons mirrored");
        }
    }

    #[test]
    fn shipped_layout_files_parse_and_validate() {
        // The files we ship in config/control-layouts/ are the same wire
        // format the store persists, and must always stay loadable.
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/control-layouts");
        for name in ["default.toml", "left-handed.toml"] {
            let path = base.join(name);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            let profile: ControlProfile = toml::from_str(&text)
                .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
            validate(&profile)
                .unwrap_or_else(|e| panic!("validate {}: {e}", path.display()));
            assert!(profile.buttons.len() >= 8, "{}: all actions present", name);
        }
    }
}
