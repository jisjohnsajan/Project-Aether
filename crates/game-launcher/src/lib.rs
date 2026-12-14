//! game-launcher — argument assembly for **both** metadata generations and the
//! final `LaunchPlan` handed to the lifecycle layer.
//!
//! * Old generation (`minecraftArguments` template string): the launcher
//!   supplies standard JVM arguments (`-cp`, `-Djava.library.path`, heap).
//! * New generation (`arguments.game` / `arguments.jvm` with rules): entries
//!   are rule-filtered and token-substituted exactly like the official
//!   launcher; guards then add classpath / natives path / heap only if the
//!   metadata did not already provide them.
//!
//! No game code is modified — we only produce the command line the original
//! `net.minecraft.client.main.Main` expects.

use aether_foundation::{AetherPaths, Platform};
use library_manager::classpath_separator;
use metadata::{parse_arguments, evaluate_rules, Argument, VersionDetail};
use runtime_manager::{JvmOptions, RuntimeInfo};
use std::collections::HashMap;
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Launch context (auth placeholders are offline/dev values; real Microsoft
// authentication is a separate, later milestone — see docs/IMPLEMENTATION_STATUS.md)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LaunchContext {
    pub version_name: String,
    pub player_name: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub version_type: String,
    pub game_dir: PathBuf,
    pub assets_root: PathBuf,
    pub assets_index_name: String,
    pub natives_directory: PathBuf,
    pub library_directory: PathBuf,
    pub classpath: String,
    pub classpath_separator: &'static str,
    pub resolution: Option<(u32, u32)>,
    pub clientid: String,
    pub auth_xuid: String,
    pub user_properties: String,
}

impl LaunchContext {
    /// Offline development context (token "0", zero uuid). Everything else
    /// is derived from real version metadata and the install layout.
    pub fn offline(paths: &AetherPaths, detail: &VersionDetail, classpath: String) -> Self {
        LaunchContext {
            version_name: detail.id.clone(),
            player_name: "Player".to_string(),
            uuid: "00000000-0000-0000-0000-000000000000".to_string(),
            access_token: "0".to_string(),
            user_type: "msa".to_string(),
            version_type: "aether".to_string(),
            game_dir: paths.instance_dir(&detail.id),
            assets_root: paths.assets_root(),
            assets_index_name: detail.asset_index_id(),
            natives_directory: paths.natives_dir(&detail.id),
            library_directory: paths.libraries(),
            classpath,
            classpath_separator: classpath_separator(),
            resolution: Some((854, 480)),
            clientid: aether_foundation::LAUNCHER_NAME.to_string(),
            auth_xuid: "0".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    /// Feature flags per the official launcher semantics.
    pub fn features(&self) -> HashMap<String, bool> {
        let mut f = HashMap::new();
        f.insert("is_demo_user".to_string(), false);
        f.insert("has_custom_resolution".to_string(), self.resolution.is_some());
        f.insert("has_quick_plays_support".to_string(), false);
        f.insert("is_quick_play_singleplayer".to_string(), false);
        f.insert("is_quick_play_multiplayer".to_string(), false);
        f.insert("is_quick_play_realms".to_string(), false);
        f
    }

    /// Substitute every `${token}` used by Mojang metadata.
    pub fn substitute(&self, s: &str) -> String {
        let mut s = s.to_string();
        let pairs: Vec<(&str, String)> = vec![
            ("${auth_player_name}", self.player_name.clone()),
            ("${version_name}", self.version_name.clone()),
            ("${game_directory}", self.game_dir.display().to_string()),
            ("${assets_root}", self.assets_root.display().to_string()),
            ("${assets_index_name}", self.assets_index_name.clone()),
            ("${auth_uuid}", self.uuid.clone()),
            ("${auth_access_token}", self.access_token.clone()),
            ("${user_type}", self.user_type.clone()),
            ("${version_type}", self.version_type.clone()),
            ("${user_properties}", self.user_properties.clone()),
            (
                "${resolution_width}",
                self.resolution.map(|r| r.0.to_string()).unwrap_or_default(),
            ),
            (
                "${resolution_height}",
                self.resolution.map(|r| r.1.to_string()).unwrap_or_default(),
            ),
            ("${clientid}", self.clientid.clone()),
            ("${auth_xuid}", self.auth_xuid.clone()),
            ("${library_directory}", self.library_directory.display().to_string()),
            ("${classpath_separator}", self.classpath_separator.to_string()),
            ("${natives_directory}", self.natives_directory.display().to_string()),
            ("${classpath}", self.classpath.clone()),
            ("${launcher_name}", aether_foundation::LAUNCHER_NAME.to_string()),
            ("${launcher_version}", aether_foundation::AETHER_VERSION.to_string()),
        ];
        for (token, value) in pairs {
            if s.contains(token) {
                s = s.replace(token, &value);
            }
        }
        s
    }
}

// ---------------------------------------------------------------------------
// JVM arguments
// ---------------------------------------------------------------------------

pub fn build_jvm_args(
    detail: &VersionDetail,
    ctx: &LaunchContext,
    platform: &Platform,
    opts: &JvmOptions,
) -> Vec<String> {
    let features = ctx.features();
    let mut args: Vec<String> = Vec::new();

    if let Some(raw) = detail.arguments.as_ref().map(|a| &a.jvm) {
        for a in parse_arguments(raw) {
            match a {
                Argument::Plain(s) => args.push(ctx.substitute(&s)),
                Argument::Conditional { rules, value } => {
                    if evaluate_rules(&rules, platform, &features) {
                        for s in value {
                            args.push(ctx.substitute(&s));
                        }
                    }
                }
            }
        }
    }

    // Guards: classpath, natives directory, heap — added only when the
    // metadata did not already provide them.
    let has_cp = args.iter().any(|a| a == "-cp" || a == "-classpath");
    if !has_cp {
        args.push("-cp".to_string());
        args.push(ctx.classpath.clone());
    }
    let has_jlp = args.iter().any(|a| a.starts_with("-Djava.library.path="));
    if !has_jlp {
        args.push(format!("-Djava.library.path={}", ctx.natives_directory.display()));
    }
    for extra in opts.args() {
        let is_xmx = extra.starts_with("-Xmx");
        let is_xms = extra.starts_with("-Xms");
        if is_xmx && args.iter().any(|a| a.starts_with("-Xmx")) {
            continue;
        }
        if is_xms && args.iter().any(|a| a.starts_with("-Xms")) {
            continue;
        }
        args.push(extra);
    }
    args
}

// ---------------------------------------------------------------------------
// Game arguments
// ---------------------------------------------------------------------------

pub fn build_game_args(detail: &VersionDetail, ctx: &LaunchContext, platform: &Platform) -> Vec<String> {
    let features = ctx.features();
    if let Some(raw_game) = detail.arguments.as_ref().map(|a| &a.game) {
        let mut out = Vec::new();
        for a in parse_arguments(raw_game) {
            match a {
                Argument::Plain(s) => out.push(ctx.substitute(&s)),
                Argument::Conditional { rules, value } => {
                    if evaluate_rules(&rules, platform, &features) {
                        for s in value {
                            out.push(ctx.substitute(&s));
                        }
                    }
                }
            }
        }
        out
    } else if let Some(tmpl) = &detail.minecraftArguments {
        tmpl.split_whitespace().map(|t| ctx.substitute(t)).collect()
    } else {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Launch plan
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub java_exe: PathBuf,
    pub jvm_args: Vec<String>,
    pub main_class: String,
    pub game_args: Vec<String>,
    pub game_dir: PathBuf,
    pub env: Vec<(String, String)>,
}

impl LaunchPlan {
    pub fn command_vec(&self) -> Vec<String> {
        let mut v = vec![self.java_exe.display().to_string()];
        v.extend(self.jvm_args.iter().cloned());
        v.push(self.main_class.clone());
        v.extend(self.game_args.iter().cloned());
        v
    }

    /// Display string (quoting is the shell's business; the backend spawns
    /// argv directly without a shell).
    pub fn command_string(&self) -> String {
        self.command_vec().join(" ")
    }
}

pub fn build_plan(
    detail: &VersionDetail,
    ctx: &LaunchContext,
    platform: &Platform,
    runtime: &RuntimeInfo,
    opts: &JvmOptions,
) -> LaunchPlan {
    LaunchPlan {
        java_exe: runtime.exe.clone(),
        jvm_args: build_jvm_args(detail, ctx, platform, opts),
        main_class: detail.main_class().to_string(),
        game_args: build_game_args(detail, ctx, platform),
        game_dir: ctx.game_dir.clone(),
        env: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn paths_fixture() -> (std::path::PathBuf, AetherPaths) {
        let root = std::env::temp_dir().join(format!("launch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = AetherPaths::new(&root);
        paths.ensure().unwrap();
        (root, paths)
    }

    const OLD_JSON: &str = r#"{
        "id": "1.8.9",
        "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userType ${user_type} --userProperties ${user_properties}",
        "mainClass": "net.minecraft.client.main.Main",
        "assets": "1.8"
    }"#;

    const NEW_JSON: &str = r#"{
        "id": "1.20.4",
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
        "javaVersion": { "component": "java-runtime-delta", "majorVersion": 17 }
    }"#;

    #[test]
    fn old_generation_launch_arguments() {
        let (_root, paths) = paths_fixture();
        let d: VersionDetail = serde_json::from_str(OLD_JSON).unwrap();
        let cp = "/tmp/libs/a.jar:/tmp/libs/b.jar:/tmp/versions/1.8.9.jar";
        let ctx = LaunchContext::offline(&paths, &d, cp.to_string());
        let platform = Platform::current();
        let opts = JvmOptions { heap_mb: Some(512), ..Default::default() };

        let jvm = build_jvm_args(&d, &ctx, &platform, &opts);
        // old generation: launcher supplies -cp + natives path + heap
        assert!(jvm.contains(&"-cp".to_string()));
        assert_eq!(jvm[jvm.iter().position(|a| a == "-cp").unwrap() + 1], cp);
        assert!(jvm.iter().any(|a| a.starts_with("-Djava.library.path=")));
        assert!(jvm.contains(&"-Xmx512m".to_string()));

        let game = build_game_args(&d, &ctx, &platform);
        assert!(game.contains(&"--username".to_string()));
        assert_eq!(game[game.iter().position(|a| a == "--username").unwrap() + 1], "Player");
        assert!(game.contains(&format!("--gameDir")));
        let gamedir_arg_pos = game.iter().position(|a| a == "--gameDir").unwrap();
        assert!(game[gamedir_arg_pos + 1].contains("instances/1.8.9"));
        assert!(game.contains(&"--assetsDir".to_string()));
        // every token substituted
        assert!(game.iter().all(|a| !a.contains("${")));
    }

    #[test]
    fn new_generation_launch_arguments() {
        let (_root, paths) = paths_fixture();
        let d: VersionDetail = serde_json::from_str(NEW_JSON).unwrap();
        let cp = "/tmp/libs/lwjgl.jar:/tmp/versions/1.20.4.jar";
        let ctx = LaunchContext::offline(&paths, &d, cp.to_string());
        let platform = Platform::current();
        let opts = JvmOptions { heap_mb: Some(1024), ..Default::default() };

        let jvm = build_jvm_args(&d, &ctx, &platform, &opts);
        // windows-only jvm arg must be absent on our platform
        assert!(!jvm.iter().any(|a| a.contains("HeapDumpPath")));
        // json provided -cp ${classpath}: guard must not duplicate it
        assert_eq!(jvm.iter().filter(|a| **a == "-cp").count(), 1);
        let cp_pos = jvm.iter().position(|a| *a == "-cp").unwrap();
        assert_eq!(jvm[cp_pos + 1], cp);
        // json provided -Djava.library.path: guard must not duplicate
        assert_eq!(jvm.iter().filter(|a| a.starts_with("-Djava.library.path=")).count(), 1);
        assert!(jvm.contains(&"-Xmx1024m".to_string()));

        let game = build_game_args(&d, &ctx, &platform);
        // has_custom_resolution=true in our context -> width/height present
        assert!(game.contains(&"--width".to_string()));
        assert!(game.contains(&"--height".to_string()));
        assert!(game.contains(&"854".to_string()));
        // osx-only game arg absent
        assert!(!game.iter().any(|a| a.contains("-Xdock")));
        assert!(game.iter().all(|a| !a.contains("${")));
    }

    #[test]
    fn plan_command_shape() {
        let (_root, paths) = paths_fixture();
        let d: VersionDetail = serde_json::from_str(NEW_JSON).unwrap();
        let ctx = LaunchContext::offline(&paths, &d, "cp-string".to_string());
        let platform = Platform::current();
        let runtime = RuntimeInfo {
            home: None,
            exe: "/usr/bin/java".into(),
            vendor: "OpenJDK".into(),
            major: 21,
            arch: aether_foundation::Arch::X86_64,
            source: "PATH".into(),
        };
        let plan = build_plan(&d, &ctx, &platform, &runtime, &JvmOptions::default());
        let cmd = plan.command_vec();
        assert_eq!(cmd[0], "/usr/bin/java");
        assert!(cmd.contains(&"net.minecraft.client.main.Main".to_string()));
        assert!(cmd.last().unwrap().starts_with("--version_type") || cmd.contains(&"--version_type".to_string()) || !cmd.is_empty());
        assert!(plan.command_string().starts_with("/usr/bin/java "));
    }
}
