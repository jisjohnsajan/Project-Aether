//! metadata — Mojang piston-meta manifest and version JSON parsing.
//!
//! Handles both metadata generations:
//! * **old** (`minecraftArguments` string, no `arguments`, no `javaVersion`),
//! * **new** (`arguments.game` / `arguments.jvm` with rule objects, `javaVersion`).
//!
//! Rules are evaluated against the platform model from `aether-foundation`, which is
//! also how an Android backend maps itself into Mojang's linux/windows/osx space.

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use aether_foundation::{AetherError, Platform, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest.json";
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net/";
pub const LIBRARIES_FALLBACK_URL: &str = "https://libraries.minecraft.net/";

// ---------------------------------------------------------------------------
// HTTP helpers (shared across the backend; host-side only — feature "http")
// ---------------------------------------------------------------------------

#[cfg(feature = "http")]
pub fn http_get_text(url: &str, timeout_secs: u64) -> Result<String> {
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .call()
        .map_err(|e| AetherError::Http { url: url.to_string(), msg: e.to_string() })?;
    if resp.status() != 200 {
        return Err(AetherError::Http {
            url: url.to_string(),
            msg: format!("status {}", resp.status()),
        });
    }
    let mut buf = String::new();
    resp.into_reader()
        .read_to_string(&mut buf)
        .map_err(|e| AetherError::Http { url: url.to_string(), msg: e.to_string() })?;
    Ok(buf)
}

#[cfg(feature = "http")]
pub fn http_get_json<T: serde::de::DeserializeOwned>(url: &str, timeout_secs: u64) -> Result<T> {
    let txt = http_get_text(url, timeout_secs)?;
    Ok(serde_json::from_str(&txt)?)
}

// ---------------------------------------------------------------------------
// Version manifest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String, // release | snapshot | old_beta | old_alpha
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub releaseTime: Option<String>,
    #[serde(default)]
    pub complianceLevel: Option<u64>,
}

impl VersionManifest {
    #[cfg(feature = "http")]
    pub fn fetch(url: &str, timeout_secs: u64) -> Result<Self> {
        http_get_json(url, timeout_secs)
    }

    pub fn load_file(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&s)?)
    }

    pub fn save_file(&self, path: &Path) -> Result<()> {
        fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&ManifestEntry> {
        self.versions.iter().find(|v| v.id == id)
    }

    pub fn count_by_kind(&self, kind: &str) -> usize {
        self.versions.iter().filter(|v| v.kind == kind).count()
    }
}

// ---------------------------------------------------------------------------
// Version detail (per-version JSON)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionDetail {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    /// Old metadata generation: a single template string.
    #[serde(default)]
    pub minecraftArguments: Option<String>,
    #[serde(default)]
    pub mainClass: Option<String>,
    /// New metadata generation: structured arguments with rules.
    #[serde(default)]
    pub arguments: Option<RawArguments>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub javaVersion: Option<JavaVersion>,
    #[serde(default)]
    pub assetIndex: Option<AssetIndexRef>,
    /// Old metadata carries the asset id here ("legacy", "1.8", ...).
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: Option<HashMap<String, DownloadRef>>,
    #[serde(default)]
    pub minimumLauncherVersion: Option<u64>,
    #[serde(default)]
    pub releaseTime: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RawArguments {
    #[serde(default)]
    pub game: Vec<Value>,
    #[serde(default)]
    pub jvm: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct JavaVersion {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
    #[serde(default)]
    pub released: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub totalSize: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DownloadRef {
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

impl VersionDetail {
    #[cfg(feature = "http")]
    pub fn fetch(url: &str, timeout_secs: u64) -> Result<Self> {
        http_get_json(url, timeout_secs)
    }

    pub fn load_file(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&s)?)
    }

    pub fn save_file(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn uses_new_arguments(&self) -> bool {
        self.arguments
            .as_ref()
            .map(|a| !a.game.is_empty())
            .unwrap_or(false)
    }

    pub fn main_class(&self) -> &str {
        self.mainClass.as_deref().unwrap_or("net.minecraft.client.main.Main")
    }

    pub fn client_download(&self) -> Option<&DownloadRef> {
        self.downloads.as_ref()?.get("client")
    }

    pub fn java_requirement_raw(&self) -> Option<(String, u32)> {
        self.javaVersion
            .as_ref()
            .map(|j| (j.component.clone(), j.major_version))
    }

    pub fn asset_index_id(&self) -> String {
        self.assetIndex
            .as_ref()
            .map(|a| a.id.clone())
            .or(self.assets.clone())
            .unwrap_or_else(|| "legacy".to_string())
    }
}

// ---------------------------------------------------------------------------
// Libraries
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub downloads: Option<LibDownloads>,
    /// os name -> classifier suffix (e.g. "linux" -> "natives-linux").
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LibDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Artifact {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// `group:artifact:version[:classifier]` -> relative maven path.
pub fn maven_relative_path(name: &str, classifier: Option<&str>) -> Result<String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return Err(AetherError::Other(format!("bad maven coordinate: {name}")));
    }
    let classifier = classifier.or_else(|| parts.get(3).copied());
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    Ok(format!("{group}/{artifact}/{version}/{file}"))
}

// ---------------------------------------------------------------------------
// Rules
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct Rule {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub os: Option<OsRule>,
    /// Launcher feature flags (is_demo_user, has_custom_resolution, ...).
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

pub fn rule_matches(r: &Rule, platform: &Platform, features: &HashMap<String, bool>) -> bool {
    if let Some(os) = &r.os {
        if let Some(name) = &os.name {
            if *name != platform.mojang_os() {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if !platform.matches_rule_arch(arch) {
                return false;
            }
        }
        // OS-version regex rules (old osx 10.5.x compat) do not apply to us.
        if os.version.is_some() {
            return false;
        }
    }
    if let Some(f) = &r.features {
        for (k, want) in f {
            if features.get(k) != Some(want) {
                return false;
            }
        }
    }
    true
}

/// Launcher rule semantics: the last matching rule wins; entries with rules
/// are included only when the evaluation ends on "allow".
pub fn evaluate_rules(rules: &[Rule], platform: &Platform, features: &HashMap<String, bool>) -> bool {
    let mut allowed = false;
    for r in rules {
        if rule_matches(r, platform, features) {
            allowed = r.action.as_deref() == Some("allow");
        }
    }
    allowed
}

// ---------------------------------------------------------------------------
// Structured arguments (new metadata generation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Argument {
    Plain(String),
    Conditional {
        rules: Vec<Rule>,
        value: Vec<String>,
    },
}

/// Parse a raw `arguments.game` / `arguments.jvm` array of plain strings or
/// `{"rules":[...], "value": "..." | [...]}` objects.
pub fn parse_arguments(raw: &[Value]) -> Vec<Argument> {
    let mut out = Vec::new();
    for v in raw {
        match v {
            Value::String(s) => out.push(Argument::Plain(s.clone())),
            Value::Object(o) => {
                let rules: Vec<Rule> = o
                    .get("rules")
                    .and_then(|r| serde_json::from_value(r.clone()).ok())
                    .unwrap_or_default();
                let values: Vec<String> = match o.get("value") {
                    Some(Value::String(s)) => vec![s.clone()],
                    Some(Value::Array(a)) => a
                        .iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect(),
                    _ => vec![],
                };
                if rules.is_empty() {
                    for s in values {
                        out.push(Argument::Plain(s));
                    }
                } else {
                    out.push(Argument::Conditional { rules, value: values });
                }
            }
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Asset index
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetObject {
    pub hash: String,
    #[serde(default)]
    pub size: u64,
}

impl AssetIndex {
    #[cfg(feature = "http")]
    pub fn fetch(url: &str, timeout_secs: u64) -> Result<Self> {
        http_get_json(url, timeout_secs)
    }

    pub fn load_file(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&s)?)
    }
}

// ---------------------------------------------------------------------------
// Tests (offline fixtures)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const OLD_FORMAT_JSON: &str = r#"{
        "id": "1.8.9-fixture",
        "type": "release",
        "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userType ${user_type} --userProperties ${user_properties}",
        "mainClass": "net.minecraft.client.main.Main",
        "assets": "1.8",
        "libraries": [
            {
                "name": "com.mojang:brigadier:1.0.17",
                "downloads": {
                    "artifact": {
                        "path": "com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar",
                        "url": "https://libraries.minecraft.net/com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar",
                        "sha1": "c41cf4a82788ab02ab0e4b8c3e8e8c9a9b5b5e5c",
                        "size": 23723
                    }
                }
            },
            {
                "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4",
                "natives": { "linux": "natives-linux", "windows": "natives-windows" },
                "downloads": {
                    "classifiers": {
                        "natives-linux": {
                            "path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar",
                            "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar",
                            "sha1": "2b03a3e05d95ae7c7b57e5ae0fd1c4cdaaefd7d2",
                            "size": 568599
                        }
                    }
                }
            },
            {
                "name": "tv.twitch:twitch-platform:5.16",
                "rules": [ { "action": "allow", "os": { "name": "windows" } } ]
            }
        ],
        "downloads": {
            "client": { "url": "https://example.invalid/client.jar", "sha1": "aabb", "size": 10 }
        }
    }"#;

    const NEW_FORMAT_JSON: &str = r#"{
        "id": "1.20.4-fixture",
        "arguments": {
            "game": [
                "--username", "${auth_player_name}",
                "--version", "${version_name}",
                { "rules": [ { "action": "allow", "features": { "has_custom_resolution": true } } ],
                  "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"] },
                { "rules": [ { "action": "allow", "os": { "name": "osx" } } ], "value": "-Xdock:name=Minecraft" }
            ],
            "jvm": [
                { "rules": [ { "action": "allow", "os": { "name": "windows" } } ],
                  "value": "-XX:HeapDumpPath=MojangTricks" },
                "-Djava.library.path=${natives_directory}",
                "-cp", "${classpath}"
            ]
        },
        "mainClass": "net.minecraft.client.main.Main",
        "javaVersion": { "component": "java-runtime-gamma", "majorVersion": 17 },
        "assetIndex": { "id": "5", "sha1": "dd", "size": 1, "totalSize": 2, "url": "https://example.invalid/5.json" },
        "libraries": [
            { "name": "org.lwjgl:lwjgl:3.3.2",
              "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.3.2/lwjgl-3.3.2.jar",
                "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.2/lwjgl-3.3.2.jar",
                "sha1": "ee", "size": 100 } } }
        ],
        "downloads": {
            "client": { "url": "https://example.invalid/client.jar", "sha1": "cc", "size": 20 }
        }
    }"#;

    #[test]
    fn parses_old_format() {
        let d: VersionDetail = serde_json::from_str(OLD_FORMAT_JSON).unwrap();
        assert!(!d.uses_new_arguments());
        assert_eq!(d.main_class(), "net.minecraft.client.main.Main");
        assert!(d.minecraftArguments.as_ref().unwrap().contains("${auth_player_name}"));
        assert_eq!(d.asset_index_id(), "1.8");
        assert_eq!(d.java_requirement_raw(), None);
        assert_eq!(d.libraries.len(), 3);
        let cd = d.client_download().unwrap();
        assert_eq!(cd.size, Some(10));
    }

    #[test]
    fn parses_new_format() {
        let d: VersionDetail = serde_json::from_str(NEW_FORMAT_JSON).unwrap();
        assert!(d.uses_new_arguments());
        assert_eq!(
            d.java_requirement_raw().unwrap(),
            ("java-runtime-gamma".to_string(), 17)
        );
        assert_eq!(d.asset_index_id(), "5");
        assert_eq!(d.main_class(), "net.minecraft.client.main.Main");
    }

    #[test]
    fn rule_evaluation() {
        let linux = Platform { os: aether_foundation::OsName::Linux, arch: aether_foundation::Arch::X86_64 };
        let mut features = HashMap::new();
        features.insert("has_custom_resolution".to_string(), true);

        let rules: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"windows"}}]"#).unwrap();
        assert!(!evaluate_rules(&rules, &linux, &features));

        let rules: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"linux"}}]"#).unwrap();
        assert!(evaluate_rules(&rules, &linux, &features));

        let rules: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"linux","arch":"x86"}}]"#)
                .unwrap();
        assert!(!evaluate_rules(&rules, &linux, &features));

        let rules: Vec<Rule> = serde_json::from_str(
            r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#,
        )
        .unwrap();
        assert!(evaluate_rules(&rules, &linux, &features));
        features.insert("has_custom_resolution".to_string(), false);
        assert!(!evaluate_rules(&rules, &linux, &features));
    }

    #[test]
    fn parse_arguments_mixed() {
        let d: VersionDetail = serde_json::from_str(NEW_FORMAT_JSON).unwrap();
        let game = parse_arguments(&d.arguments.as_ref().unwrap().game);
        assert_eq!(game.len(), 6); // 4 plain + 2 conditional
        assert!(matches!(game[0], Argument::Plain(ref s) if s == "--username"));
        let jvm = parse_arguments(&d.arguments.as_ref().unwrap().jvm);
        assert_eq!(jvm.len(), 4); // 1 conditional + 3 plain
    }

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_relative_path("org.lwjgl.lwjgl:lwjgl-platform:2.9.4", Some("natives-linux"))
                .unwrap(),
            "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar"
        );
        assert_eq!(
            maven_relative_path("com.mojang:brigadier:1.0.17", None).unwrap(),
            "com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar"
        );
        assert!(maven_relative_path("a.b:c:1.0:natives-linux", None)
            .unwrap()
            .ends_with("c-1.0-natives-linux.jar"));
        assert!(maven_relative_path("bad-name", None).is_err());
    }

    #[test]
    fn manifest_fixture() {
        let json = r#"{
            "latest": { "release": "1.21.4", "snapshot": "25w02a" },
            "versions": [
                { "id": "1.21.4", "type": "release", "url": "https://example.invalid/1.21.4.json", "time": "t", "releaseTime": "t" },
                { "id": "25w02a", "type": "snapshot", "url": "https://example.invalid/25w02a.json" }
            ]
        }"#;
        let m: VersionManifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.latest.release, "1.21.4");
        assert!(m.find("1.21.4").is_some());
        assert_eq!(m.count_by_kind("release"), 1);
        assert_eq!(m.count_by_kind("snapshot"), 1);
    }
}
