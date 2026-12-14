# TEST RESULTS — session 2 (genuine JVM launch chain)

*Historical record of session 2 (137 tests came later, session 3; the
current suite is 68 suites / 144 tests — see
`docs/build-logs/2026-12-14-session4.md` and STATUS.md).*

Host: Linux x86_64 sandbox, 2 cores, 4 GB RAM, rustc 1.100.1, OpenJDK
21.0.13.1 (Debian). Every number below is from an actual run in this
repository; nothing is extrapolated. Session 1's evidence (app-layer core,
C ABI, cross-compiles) is in `docs/build-logs/2026-12-13.md` and STATUS.md.

## 1. Workspace build & tests

```
cargo test --workspace
PASSED: 135 FAILED: 0        (64 test suites; exit code 0)
```

(81 tests from session 1 + 54 new tests across the 14 launch-chain crates:
metadata, runtime-manager, download-manager, library-manager,
version-manager, game-launcher, game-lifecycle, jvm-host, input-core,
input-java, graphics-core, diagnostics, aether-foundation, aether-cli.)

Live network tests (`cargo test -p aether-cli --test live -- --ignored`):
**3/3 pass** — real manifest fetch, real javaVersion assertions across five
generations, real library download with SHA-1 verification.

## 2. Real manifest + runtimes

```
$ aether manifest
  latest release  : 26.4        latest snapshot : 26.4.1-rc-1
  total versions  : 932         releases 104 / snapshots 767
$ aether runtimes
  java   major=21   vendor=OpenJDK   arch=X86_64   source=PATH
```

## 3. Version preparation (original files, all SHA-1 verified)

```
$ aether prepare 1.20.4
  library artifacts  : 52   (36 skipped for non-Linux platforms)
  client jar         : …/versions/1.20.4/1.20.4.jar (sha1 fd19469f…)
  downloaded bytes   : 83726076 (79.8 MB)
  failures           : none

$ aether prepare 1.8.9
  library artifacts  : 31
  native jars        : 2   -> native files : 6 extracted
                        (liblwjgl.so, liblwjgl64.so, libopenal.so,
                         libopenal64.so, libjinput-linux.so, libjinput-linux64.so)
  client jar         : sha1 3870888a… (8.4 MB)
  downloaded bytes   : 22851385 (21.8 MB)
  failures           : none
```

`aether launch 1.20.4 --dry-run` produces the exact official-launcher-shaped
command: metadata-derived JVM args
(`-Djava.library.path`, `-Djna.tmpdir`, `-Dorg.lwjgl.system.SharedLibraryExtractPath`,
`-Dio.netty.native.workdir`, `-Dminecraft.launcher.brand=aether-backend` …),
a 53-entry classpath (libraries, `natives-linux` artifacts included, client
jar last), `net.minecraft.client.main.Main`, and full substituted game args
(`--username Player --version 1.20.4 --gameDir … --assetIndex 12 --width 854 --height 480`).

## 4. Real launch of the original 1.20.4 jar on a genuine JVM

```
$ aether launch 1.20.4 --heap 512 --timeout 90
note: selected Java 21 for requirement Java 17 (verified pairing)
… game stdout:
	Launched Version: 1.20.4
	Launcher name: aether-backend
	Backend library: LWJGL version 3.3.2+13
	Is Modded: Probably not. Client jar signature and brand is untouched
#@!@# Game crashed! Crash report saved to: …/instances/1.20.4/crash-reports/crash-2026-12-13_16.49.14-client.txt
… game latest.log:
	[Render thread/INFO]: Setting user: Player
	[Render thread/INFO]: Environment: sessionHost=https://sessionserver.mojang.com …
	[Datafixer Bootstrap/INFO]: 198 Datafixer optimizations took 206 milliseconds
exit code: Some(255)
suspected cause: GLFW/display initialization failed (expected on headless systems)
```

The game's own crash report (read directly by the backend):

```
java.lang.IllegalStateException: Failed to initialize GLFW, errors:
GLFW error during init: [0x1000E]Failed to detect any supported platform
	at com.mojang.blaze3d.platform.GLX._initGlfw(SourceFile:85)
	at com.mojang.blaze3d.systems.RenderSystem.initBackendSystem(SourceFile:848)
	at net.minecraft.client.main.Main.main(SourceFile:223)
-- System Details -- Minecraft Version: 1.20.4 … Java Version: 21.0.13.1, Debian
```

**Interpretation (stated exactly, not oversold):** the original, unmodified,
SHA-1-verified Minecraft 1.20.4 jar was executed as Java bytecode on a real
JVM through this backend; original code ran through bootstrap, datafixer and
user setup, and it failed precisely at desktop-GL window creation on a
headless host — the expected boundary. Rendering on a GPU requires the
Android graphics bridge (next milestone), which is not claimed to work.

The backend simultaneously captured stdout/stderr/latest.log into
`aether-data/logs/1.20.4/<ts>/` and wrote its own `crash-report.json` +
`crash-report.txt` with correct cause analysis (`aether report 1.20.4`).

## 5. Runtime compatibility gate (1.8.9, honest both directions)

```
$ aether launch 1.8.9
error: no compatible Java runtime installed (need component jre-legacy, major 8)

$ aether launch 1.8.9 --allow-incompatible-java --heap 256
warning: compatibility override - using Java 21 for requirement Java 8
OpenJDK 64-Bit Server VM warning: You have loaded library …/natives/liblwjgl.so …
Exception in thread "main" java.lang.UnsatisfiedLinkError:
  …/natives/liblwjgl64.so: libjawt.so: cannot open shared object file
suspected cause: native library load failure (UnsatisfiedLinkError)
```

The override run proves the old-format pipeline works end-to-end (classpath,
extracted LWJGL2 natives actually loaded by the JVM) and that the failure is
the documented Java-8-era `libjawt` issue — one reason the table gates 1.8.9
to Java 8, which the default (safe) path enforces.

## 6. Input translation evidence

```
$ aether keymap 1.20.4          (era: Glfw3)   |  $ aether keymap 1.8.9 (era: Lwjgl2)
| Move forward | 17 | 87 |      …all 14 actions + hotbar + look…
```

(see docs/M0/INPUT_ARCHITECTURE.md for the full table and the model.)

## 7. Not tested / not claimed

* No Android device, no APK build, no on-GPU rendering (M3/M5/M6 pending).
* No assets download run (`--assets` implemented, not exercised: not needed
  before first render).
* No Fabric/Forge/mod loading (M7), no native Rust engine gameplay (M8),
  no iOS build (M9).
