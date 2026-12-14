//! jvm-host — the "how is the JVM hosted" seam of the backend.
//!
//! Two hosting models, one interface:
//!
//! 1. **Desktop / development / CI** (`DesktopProcessHost`): the JVM is an
//!    out-of-process `java` child process. This is what the offline test
//!    pipeline in this repository exercises.
//! 2. **Android / in-process** (`inproc::InProcessJvm`, **implemented and
//!    verified**): the app `dlopen`s `libjvm.so` from a mobile OpenJDK build
//!    (PojavLauncherTeam / AngelAuraMC multi-arch builds, bionic libc, four
//!    ABIs), calls `JNI_CreateJavaVM` with the launcher-generated options
//!    (`-Djava.class.path=<classpath>`, `-Djava.library.path=<natives>`,
//!    `-Xmx…`), and invokes `net.minecraft.client.main.Main` via
//!    `main([Ljava/lang/String;)V`. The module is tested on real desktop
//!    JREs (Linux, OpenJDK 21) — including loading *real Mojang library
//!    classes from a SHA1-verified jar* — in `inproc` tests and
//!    `tests/live_mojang_in_jvm.rs`; on Android only the libjvm source
//!    changes (bundled mobile OpenJDK inside the APK).
//!
//! See docs/M0/JVM_COMPATIBILITY.md and docs/adr/ADR-006-jvm-research.md.

pub mod inproc;
pub mod jni_sys;

use aether_foundation::Result;
use game_launcher::LaunchPlan;
use game_lifecycle::LaunchHandle;
use std::path::Path;

pub use inproc::{locate_libjvm, InProcessJvm, LibJvm};

pub trait JvmHost {
    /// Identifier used in diagnostics ("desktop-process", "android-jni", ...).
    fn name(&self) -> &'static str;

    /// Whether the JVM runs inside this process (the Android JNI model).
    fn in_process(&self) -> bool;

    /// Start the game as configured by `plan`; logs go to `log_dir`.
    fn start(&self, plan: &LaunchPlan, log_dir: &Path) -> Result<LaunchHandle>;
}

/// Desktop development host: the JVM as a child process.
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopProcessHost;

impl JvmHost for DesktopProcessHost {
    fn name(&self) -> &'static str {
        "desktop-process"
    }

    fn in_process(&self) -> bool {
        false
    }

    fn start(&self, plan: &LaunchPlan, log_dir: &Path) -> Result<LaunchHandle> {
        game_lifecycle::spawn(plan, log_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_host_spawns_and_reaps() {
        let dir = std::env::temp_dir().join(format!("host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plan = LaunchPlan {
            java_exe: "/bin/sh".into(),
            jvm_args: vec!["-c".into()],
            main_class: "exit 0".into(),
            game_args: vec![],
            game_dir: dir.join("game").into(),
            env: vec![],
        };
        let host = DesktopProcessHost;
        assert_eq!(host.name(), "desktop-process");
        assert!(!host.in_process());
        let h = host.start(&plan, &dir.join("logs")).unwrap();
        let exit = h.wait(20).unwrap();
        assert_eq!(exit.code, Some(0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
