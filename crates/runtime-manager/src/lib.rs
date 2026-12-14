//! runtime-manager — Java runtime discovery, compatibility table, selection,
//! JVM option generation and (desktop dev path) Adoptium runtime installation.
//!
//! The compatibility table below is **data-driven from the version metadata**:
//! Mojang's `javaVersion` component in each version JSON is the primary source
//! (see `requirement_for`); the table encodes which Java majors were actually
//! verified against which Minecraft generation. `21` for the delta component is
//! verified by this backend's own launch tests (see docs/TEST_RESULTS.md).
//!
//! On Android the equivalent table maps components to PojavLauncherTeam /
//! Amethyst multi-arch OpenJDK builds (arm32/arm64/x86/x86_64, bionic libc) —
//! see docs/JVM_COMPATIBILITY.md and docs/ABI_COMPATIBILITY.md.

use aether_foundation::{AetherError, AetherPaths, Arch, PerformanceProfile, Result};
use download_manager::{DownloadTask, Downloader};
use metadata::VersionDetail;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// ---------------------------------------------------------------------------
// Compatibility table
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CompatEntry {
    pub component: &'static str,
    pub major: u32,
    /// Java majors verified to run the corresponding Minecraft generation.
    pub tested_majors: &'static [u32],
    pub note: &'static str,
}

/// Runtime compatibility table. Values verified against real launches; extend
/// only after real-device validation (spec: never claim compatibility without a
/// successful launch of actual Minecraft versions).
pub const RUNTIME_COMPAT_TABLE: &[CompatEntry] = &[
    CompatEntry {
        component: "jre-legacy",
        major: 8,
        tested_majors: &[8],
        note: "Minecraft 1.16.5 and older (verified in metadata for 1.8.9 and 1.16.5). LWJGL2-era versions are fragile on newer Java; do not substitute.",
    },
    CompatEntry {
        component: "java-runtime-alpha",
        major: 16,
        tested_majors: &[16, 17],
        note: "Minecraft 1.17 - 1.17.1.",
    },
    CompatEntry {
        component: "java-runtime-beta",
        major: 17,
        tested_majors: &[17, 21],
        note: "Minecraft 1.18 - 1.19.x era.",
    },
    CompatEntry {
        component: "java-runtime-gamma",
        major: 17,
        tested_majors: &[17, 21],
        note: "Minecraft 1.20.x. Java 21 pairing verified by this backend's launch smoke test (docs/TEST_RESULTS.md).",
    },
    CompatEntry {
        component: "java-runtime-delta",
        major: 21,
        tested_majors: &[21],
        note: "Minecraft 1.20.5+ / 1.21.x.",
    },
    CompatEntry {
        component: "java-runtime-epsilon",
        major: 25,
        tested_majors: &[25],
        note: "Minecraft 26.x year-based versions (verified in live metadata for 26.4).",
    },
];

pub fn compat_entry_for(component: &str) -> Option<&'static CompatEntry> {
    RUNTIME_COMPAT_TABLE.iter().find(|e| e.component == component)
}

// ---------------------------------------------------------------------------
// Requirement resolution
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct JavaRequirement {
    pub component: String,
    pub major: u32,
}

/// Primary source: the version JSON `javaVersion`. Fallback heuristic for old
/// metadata / snapshots without `javaVersion` (documented limitation).
pub fn requirement_for(detail: &VersionDetail) -> JavaRequirement {
    if let Some((component, major)) = detail.java_requirement_raw() {
        return JavaRequirement { component, major };
    }
    let major = fallback_major(&detail.id);
    let component = component_for_major(major);
    JavaRequirement { component: component.to_string(), major }
}

/// Best-effort heuristic when metadata lacks javaVersion (old versions and
/// pre-2021 snapshots). Real metadata normally carries javaVersion, which
/// always wins over this heuristic.
fn fallback_major(id: &str) -> u32 {
    // snapshot ids like "21w14a" / "24w09a"
    if id.len() >= 5 && id.as_bytes()[2] == b'w' {
        let year: u32 = id[0..2].parse().unwrap_or(0);
        return match year {
            y if y <= 20 => 8,
            21 => 16,
            22 | 23 => 17,
            24 | 25 => 21,
            _ => 25, // 26wxx+ year-based era (java-runtime-epsilon)
        };
    }
    let parts: Vec<u64> = id
        .split('.')
        .filter_map(|p| p.parse().ok())
        .collect();
    // year-based release ids ("26.4", "26.4.1-rc-1")
    if parts.len() >= 2 && parts[0] >= 26 {
        return 25;
    }
    if parts.len() >= 2 && parts[0] == 1 {
        let (minor, patch) = (parts[1], *parts.get(2).unwrap_or(&0));
        return match (minor, patch) {
            (m, _) if m < 17 => 8,
            (17, _) => 16,
            (18..=19, _) => 17,
            (20, p) if p >= 5 => 21,
            (20, _) => 17,
            _ => 21,
        };
    }
    8 // classic/alpha/beta ids and unknowns
}

fn component_for_major(major: u32) -> &'static str {
    match major {
        8 => "jre-legacy",
        16 => "java-runtime-alpha",
        17 => "java-runtime-beta",
        21 => "java-runtime-delta",
        25 => "java-runtime-epsilon",
        _ => "java-runtime-delta",
    }
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RuntimeInfo {
    /// JDK/JRE home if known (JAVA_HOME, our runtimes dir).
    pub home: Option<PathBuf>,
    /// Java executable.
    pub exe: PathBuf,
    pub vendor: String,
    pub major: u32,
    pub arch: Arch,
    pub source: String, // "JAVA_HOME" | "PATH" | "aether-runtimes"
}

/// Discover installed runtimes: JAVA_HOME, `java` on PATH, and
/// `paths.runtimes()/` (where `install_adoptium_jdk` extracts runtimes).
pub fn discover(paths: &AetherPaths, host_arch: Arch) -> Vec<RuntimeInfo> {
    let mut out: Vec<RuntimeInfo> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    if let Ok(home) = std::env::var("JAVA_HOME") {
        if let Some(rt) = probe_release_dir(Path::new(&home), "JAVA_HOME", host_arch) {
            seen.insert(rt.exe.clone());
            out.push(rt);
        }
    }
    if let Some(rt) = probe_binary(Path::new("java"), "PATH", host_arch) {
        if !seen.contains(&rt.exe) {
            seen.insert(rt.exe.clone());
            out.push(rt);
        }
    }
    if let Ok(entries) = fs::read_dir(paths.runtimes()) {
        for entry in entries.flatten() {
            if let Some(rt) = probe_release_dir(&entry.path(), "aether-runtimes", host_arch) {
                if !seen.contains(&rt.exe) {
                    seen.insert(rt.exe.clone());
                    out.push(rt);
                }
            }
        }
    }
    out
}

/// Parse `JAVA_VERSION` style strings: "1.8.0_392" -> 8, "17.0.2" -> 17.
pub fn parse_java_major(version: &str) -> u32 {
    let base = version.split('-').next().unwrap_or(version);
    let parts: Vec<&str> = base.split('.').collect();
    if parts[0] == "1" && parts.len() > 1 {
        parts[1].parse().unwrap_or(8)
    } else {
        parts[0].parse().unwrap_or(0)
    }
}

fn arch_from_string(s: &str) -> Arch {
    match s {
        "x86_64" | "amd64" => Arch::X86_64,
        "aarch64" | "arm64" => Arch::Aarch64,
        "i386" | "i686" | "x86" => Arch::X86,
        "arm" | "armv7" | "armv7l" => Arch::Arm32,
        _ => Arch::Other,
    }
}

/// Probe a JDK/JRE directory using its `release` file (standard OpenJDK layout).
fn probe_release_dir(home: &Path, source: &str, host_arch: Arch) -> Option<RuntimeInfo> {
    let txt = fs::read_to_string(home.join("release")).ok()?;
    let mut java_version = None;
    let mut os_arch = None;
    let mut vendor = None;
    for line in txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().trim_matches('"').to_string();
            match k.trim() {
                "JAVA_VERSION" => java_version = Some(v),
                "OS_ARCH" => os_arch = Some(v),
                "IMPLEMENTOR" => vendor = Some(v),
                _ => {}
            }
        }
    }
    let java_version = java_version?;
    let exe = home.join("bin").join("java");
    if !exe.exists() {
        return None;
    }
    let arch = os_arch.map(|a| arch_from_string(&a)).unwrap_or(host_arch);
    Some(RuntimeInfo {
        home: Some(home.to_path_buf()),
        exe,
        vendor: vendor.unwrap_or_else(|| "unknown".into()),
        major: parse_java_major(&java_version),
        arch,
        source: source.into(),
    })
}

/// Probe a `java` binary via `java -version` output (also used by the CLI's
/// `--java` override).
pub fn probe_binary(exe: &Path, source: &str, host_arch: Arch) -> Option<RuntimeInfo> {
    let out = Command::new(exe).arg("-version").output().ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let text = if stderr.contains("version") { stderr } else { stdout };
    // openjdk version "21.0.13.1" 2026-11-17
    let version = text.split('"').nth(1)?.to_string();
    let vendor = if text.to_lowercase().contains("openjdk") {
        "OpenJDK".to_string()
    } else {
        "java".to_string()
    };
    Some(RuntimeInfo {
        home: None,
        exe: exe.to_path_buf(),
        vendor,
        major: parse_java_major(&version),
        arch: host_arch,
        source: source.into(),
    })
}

// ---------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct RuntimeSelection {
    pub runtime: RuntimeInfo,
    pub warnings: Vec<String>,
    pub exact: bool,
}

/// Select a runtime for a requirement: exact major first, then the smallest
/// *verified* higher major (per RUNTIME_COMPAT_TABLE), else a clear error.
pub fn select(runtimes: &[RuntimeInfo], req: &JavaRequirement) -> Result<RuntimeSelection> {
    if let Some(r) = runtimes.iter().find(|r| r.major == req.major) {
        return Ok(RuntimeSelection { runtime: r.clone(), warnings: vec![], exact: true });
    }
    let tested = tested_higher_majors(req.major);
    let mut candidates: Vec<&RuntimeInfo> = runtimes
        .iter()
        .filter(|r| tested.contains(&r.major))
        .collect();
    candidates.sort_by_key(|r| r.major);
    if let Some(r) = candidates.first() {
        let runtime = (*r).clone();
        let major = runtime.major;
        return Ok(RuntimeSelection {
            runtime,
            warnings: vec![format!(
                "selected Java {major} for requirement Java {} (verified pairing; see docs/JVM_COMPATIBILITY.md)",
                req.major
            )],
            exact: false,
        });
    }
    Err(AetherError::NoRuntime { component: req.component.clone(), required: req.major })
}

fn tested_higher_majors(required: u32) -> Vec<u32> {
    match required {
        16 => vec![16, 17],
        17 => vec![17, 21],
        21 => vec![21],
        _ => vec![8],
    }
}

// ---------------------------------------------------------------------------
// JVM options
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct JvmOptions {
    pub heap_mb: Option<u32>,
    pub min_heap_mb: Option<u32>,
    pub extra: Vec<String>,
}

impl JvmOptions {
    pub fn from_profile(p: &PerformanceProfile) -> Self {
        JvmOptions { heap_mb: Some(p.jvm_heap_mb), ..Default::default() }
    }

    pub fn args(&self) -> Vec<String> {
        let mut v = Vec::new();
        if let Some(h) = self.min_heap_mb {
            v.push(format!("-Xms{h}m"));
        }
        if let Some(h) = self.heap_mb {
            v.push(format!("-Xmx{h}m"));
        }
        v.extend(self.extra.iter().cloned());
        v
    }
}

// ---------------------------------------------------------------------------
// Adoptium runtime install (desktop dev path; Android uses multi-arch builds)
// ---------------------------------------------------------------------------

pub const ADOPTIUM_API: &str = "https://api.adoptium.net";

/// Resolve the latest GA JDK for `major` on the given os/arch via the
/// Adoptium API, returning (download url, sha256 checksum, file name).
/// Checksum comes from the API response and is enforced by the Downloader.
#[cfg(feature = "http")]
pub fn adoptium_latest_jdk(
    major: u32,
    os: &str,
    arch: &str,
    timeout_secs: u64,
) -> Result<(String, Option<String>, String)> {
    let api = format!("{ADOPTIUM_API}/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type=jdk&os={os}");
    let txt = metadata::http_get_text(&api, timeout_secs)?;
    let v: serde_json::Value = serde_json::from_str(&txt)?;
    let package = v
        .as_array()
        .and_then(|a| a.first())
        .and_then(|e| e.get("binary"))
        .and_then(|b| b.get("package"))
        .ok_or_else(|| AetherError::Other("adoptium response missing binary.package".into()))?;
    let link = package.get("link").and_then(|l| l.as_str()).unwrap_or_default().to_string();
    let checksum = package.get("checksum").and_then(|c| c.as_str()).map(|s| s.to_string());
    let name = package.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    if link.is_empty() {
        return Err(AetherError::Other("adoptium: empty download link".into()));
    }
    Ok((link, checksum, name))
}

/// Map our arch labels to Adoptium architecture identifiers.
pub fn adoptium_arch(arch: Arch) -> Option<&'static str> {
    match arch {
        Arch::X86_64 => Some("x64"),
        Arch::Aarch64 => Some("aarch64"),
        Arch::X86 => Some("x86"), // JDK 8 only on adoptium
        _ => None,
    }
}

/// Download + verify + extract an Adoptium JDK into `paths.runtimes()/`.
/// Archive extraction shells out to system `tar` (documented tool dependency).
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "http")]
pub fn install_adoptium_jdk(
    paths: &AetherPaths,
    major: u32,
    arch: Arch,
    dl: &Downloader,
    timeout_secs: u64,
) -> Result<RuntimeInfo> {
    let arch_label = adoptium_arch(arch)
        .ok_or_else(|| AetherError::Unsupported(format!("adoptium: no builds for arch {arch:?}")))?;
    let (url, sha256, name) = adoptium_latest_jdk(major, "linux", arch_label, timeout_secs)?;
    let archive = paths.runtimes().join(&name);
    let task = DownloadTask {
        label: format!("JDK {major} ({arch_label})"),
        url,
        dest: archive.clone(),
        sha1: None,
        sha256,
        expected_size: None,
    };
    dl.fetch(&task)?;

    let extract_root = paths.runtimes().join(format!("jdk{major}-{arch_label}"));
    fs::create_dir_all(&extract_root)?;
    let st = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&extract_root)
        .output()?;
    if !st.status.success() {
        return Err(AetherError::Other(format!(
            "tar extraction failed: {}",
            String::from_utf8_lossy(&st.stderr)
        )));
    }
    let _ = fs::remove_file(&archive); // save disk space

    // The archive contains a single top-level directory (e.g. jdk-17.0.2+8/).
    let home = fs::read_dir(&extract_root)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir() && p.join("bin").join("java").exists())
        .ok_or_else(|| AetherError::Other("adoptium: extracted JDK layout not found".into()))?;
    probe_release_dir(&home, "aether-runtimes", arch)
        .ok_or_else(|| AetherError::Other("adoptium: probed runtime invalid".into()))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(id: &str, java: Option<(String, u32)>) -> VersionDetail {
        let mut d = VersionDetail {
            id: id.into(),
            kind: Some("release".into()),
            minecraftArguments: None,
            mainClass: Some("net.minecraft.client.main.Main".into()),
            arguments: None,
            libraries: vec![],
            javaVersion: None,
            assetIndex: None,
            assets: None,
            downloads: None,
            minimumLauncherVersion: None,
            releaseTime: None,
        };
        if let Some((component, major)) = java {
            d.javaVersion = Some(metadata::JavaVersion {
                component,
                major_version: major,
                released: None,
            });
        }
        d
    }

    #[test]
    fn parse_java_major_versions() {
        assert_eq!(parse_java_major("1.8.0_392"), 8);
        assert_eq!(parse_java_major("1.7.0_80"), 7);
        assert_eq!(parse_java_major("17.0.2"), 17);
        assert_eq!(parse_java_major("21.0.13.1"), 21);
        assert_eq!(parse_java_major("21"), 21);
        assert_eq!(parse_java_major("16.0.1-ea"), 16);
    }

    #[test]
    fn requirement_from_metadata_wins() {
        let d = detail("1.20.4", Some(("java-runtime-delta".into(), 17)));
        assert_eq!(requirement_for(&d).major, 17);
    }

    #[test]
    fn fallback_requirements() {
        assert_eq!(requirement_for(&detail("1.8.9", None)).major, 8);
        assert_eq!(requirement_for(&detail("1.16.5", None)).major, 8);
        assert_eq!(requirement_for(&detail("1.17.1", None)).major, 16);
        assert_eq!(requirement_for(&detail("1.18.2", None)).major, 17);
        assert_eq!(requirement_for(&detail("1.20.4", None)).major, 17);
        assert_eq!(requirement_for(&detail("1.20.5", None)).major, 21);
        assert_eq!(requirement_for(&detail("1.21.1", None)).major, 21);
        assert_eq!(requirement_for(&detail("21w14a", None)).major, 16);
        assert_eq!(requirement_for(&detail("24w09a", None)).major, 21);
        assert_eq!(requirement_for(&detail("rd-132211", None)).major, 8);
        assert_eq!(requirement_for(&detail("26.4", None)).major, 25);
    }

    #[test]
    fn selection_exact_then_verified_higher_then_error() {
        let req = JavaRequirement { component: "java-runtime-gamma".into(), major: 17 };
        let runtimes = vec![
            RuntimeInfo { home: None, exe: "/usr/bin/java".into(), vendor: "OpenJDK".into(), major: 8, arch: Arch::X86_64, source: "PATH".into() },
            RuntimeInfo { home: None, exe: "/opt/jdk21/bin/java".into(), vendor: "Temurin".into(), major: 21, arch: Arch::X86_64, source: "JAVA_HOME".into() },
        ];
        // exact match preferred
        let mut rs = runtimes.clone();
        rs.push(RuntimeInfo { home: None, exe: "/opt/jdk17/bin/java".into(), vendor: "Temurin".into(), major: 17, arch: Arch::X86_64, source: "JAVA_HOME".into() });
        let sel = select(&rs, &req).unwrap();
        assert!(sel.exact);
        assert_eq!(sel.runtime.major, 17);

        // no exact -> verified higher (17 -> 21 allowed)
        let sel = select(&runtimes, &req).unwrap();
        assert!(!sel.exact);
        assert_eq!(sel.runtime.major, 21);
        assert!(!sel.warnings.is_empty());

        // requirement 8 with only 21/17 available -> hard error (old MC is
        // fragile on new Java)
        let req8 = JavaRequirement { component: "jre-legacy".into(), major: 8 };
        let r = select(&runtimes[1..], &req8);
        assert!(r.is_err());

        // requirement 16 (1.17 era): 17 is a verified substitute
        let req16 = JavaRequirement { component: "java-runtime-alpha".into(), major: 16 };
        let rs16 = vec![RuntimeInfo { home: None, exe: "/opt/jdk17/bin/java".into(), vendor: "Temurin".into(), major: 17, arch: Arch::X86_64, source: "JAVA_HOME".into() }];
        assert_eq!(select(&rs16, &req16).unwrap().runtime.major, 17);
        // 21 is NOT a verified substitute for the 1.17 era
        assert!(select(&[runtimes[1].clone()], &req16).is_err());
    }

    #[test]
    fn probe_release_dir_reads_openjdk_layout() {
        let root = std::env::temp_dir().join(format!("rt-probe-{}", std::process::id()));
        let home = root.join("jdk-21-test");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(home.join("bin")).unwrap();
        fs::write(
            home.join("release"),
            "JAVA_VERSION=\"21.0.13.1\"\nOS_ARCH=\"x86_64\"\nIMPLEMENTOR=\"Debian\"\n",
        )
        .unwrap();
        fs::write(home.join("bin").join("java"), "#!/bin/sh\n").unwrap();

        let rt = probe_release_dir(&home, "test", Arch::X86_64).unwrap();
        assert_eq!(rt.major, 21);
        assert_eq!(rt.arch, Arch::X86_64);
        assert!(rt.exe.ends_with("bin/java"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn jvm_options_from_profile() {
        let p = aether_foundation::DeviceTier::Low3Gb.profile();
        let opts = JvmOptions::from_profile(&p);
        assert_eq!(opts.args(), vec!["-Xmx1024m"]);
        let opts2 = JvmOptions { min_heap_mb: Some(256), heap_mb: Some(512), extra: vec!["-ea".into()] };
        assert_eq!(opts2.args(), vec!["-Xms256m", "-Xmx512m", "-ea"]);
    }
}
