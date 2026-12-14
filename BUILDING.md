# BUILDING

## Toolchain matrix

| Target | Requirements | Status |
| --- | --- | --- |
| Host core (Linux) | Rust 1.100.1 (rust-toolchain.toml pins it), JDK 17/21 for live JVM tests | **built + tested here** (session 4: 144 tests) |
| Android universal APK | Android SDK (platforms 29+36, build-tools 35.0.0), NDK r28c (28.2.13676358), SDK cmake;3.22.1, JDK 21 (Gradle), Gradle 8.14 (wrapper), AGP 8.13.2, Kotlin 2.2.20, cargo-ndk, Rust targets aarch64/armv7/i686/x86_64 `-linux-android` | **built + dev-signed + verified here** (session 4) |
| Android engine runtime | Pojav JRE 17 tarballs ×4 ABIs (fetch-openjdk.sh, SHA256SUMS), gl4es at pin (fetch-gl4es.sh) | **vendored on demand; never committed** (~146 MB, gitignored) |
| iOS app | macOS + Xcode 16+ (or the pinned xtool route — docs/ios/XTOOL_EVALUATION.md), Rust `aarch64-apple-ios` target | scripted, not run here (no macOS) |

Android build facts used in session 4 (all installed under a local
`android-sdk/`): platforms `android-29` and `android-36`, build-tools
`35.0.0`, platform-tools (adb), NDK `28.2.13676358` (r28c — 16 KiB page
alignment default), SDK `cmake;3.22.1`; Gradle ran on the system JDK 21
while module Kotlin compiles on `jvmToolchain(17)`. The NDK/cmake/
cmdline-tools were removed afterwards only to free sandbox disk — they are
required again for any rebuild.

## Host (verification path used in this repo)

```sh
cargo build --workspace
cargo test --workspace                       # 144 tests / 68 suites
cargo run -p aether-cli --bin aether -- selftest          # 19/19 checks
cargo run -p aether-cli --bin aether -- doctor --root /tmp/aether
./tools/validation/run-ffi-smoke.sh         # C ABI from real C code (29/29)
./tools/validation/cross-check.sh            # cargo check x 5 mobile targets
```

Live JVM evidence (real network, real JDKs — session 4 log):

```sh
AETHER_LIVE=1 cargo test -p jvm-host --test live_mojang_in_jvm
AETHER_LIVE=1 cargo test -p aether-java-engine   # ENGINE_JAVA, both JDKs
```

## Gradle wrapper

The repo ships `apps/android/gradlew`, `gradlew.bat` and
`gradle/wrapper/gradle-wrapper.properties` (8.14), but **not** the
`gradle-wrapper.jar`: the global `*.jar` gitignore (anti-jar policy for a
project that must never bundle game jars) excludes it. On a fresh clone,
materialize it once with any local Gradle 8.13+:

```sh
cd apps/android && gradle wrapper --gradle-version 8.14 && cd ../..
```

`distributionSha256Sum`-style verification is available via the wrapper
properties; the distribution URL pins gradle-8.14-bin.zip.

## Android universal APK (the session-4 pipeline)

```sh
# prerequisites: SDK/NDK above + the four Rust android targets + cargo-ndk
tools/build/build-universal-apk.sh
# output: apps/android/app/build/outputs/apk/release/app-release-unsigned.apk
tools/validation/verify-abi-apk.sh apps/android/app/build/outputs/apk/release/*.apk
```

The script (order matters, each step logged in the session-4 build log):

1. For each ABI: `cargo ndk -t <target> -o jniLibs/<abi> build --release
   -p aether-ffi --no-default-features --features android-jni`
   (16 KiB page alignment included; diagnostic harness compiled OUT of the
   distribution `.so`; the `android-jni` feature pulls in the Java engine).
2. gl4es at the pinned commit via NDK toolchain file — one **fresh build
   dir per ABI** (a cached reconfigure produced wrong-machine binaries;
   caught by the verification gate, fixed by isolation).
3. Stage the vendored Pojav JRE 17 tarballs as
   `app/src/main/assets/jre/<abi>/jre17.tar.xz` — after
   `sha256sum -c SHA256SUMS` succeeds (checksum mismatch aborts the build).
4. `./gradlew assembleRelease --no-daemon` (no ABI splits — one universal
   APK; `useLegacyPackaging=false` keeps `.so` uncompressed).
5. `verify-abi-apk.sh` unzips the APK and fails unless, for **each of the
   four ABIs**, `lib/<abi>/libaether_ffi.so`, `lib/<abi>/libgl4es.so` and
   `assets/jre/<abi>/jre17.tar.xz` all exist with nonzero size (12 entries,
   plus an unexpected-ABI detector).

`assembleRelease` itself yields an **unsigned** APK (the release
signingConfig is deliberately a placeholder). The session-4 delivery then
zipaligned + development-signed it — reproducible recipe:
`tools/release/sign-apk.sh` (zipalign → apksigner with a dev keystore →
`apksigner verify --print-certs`). The delivered artifact facts (size,
SHA-256, signer certificate digest) are recorded in DELIVERY_REPORT.md.
Production signing instead uses the `AETHER_KEYSTORE` /
`AETHER_KEYSTORE_ALIAS` / `AETHER_KEYSTORE_PASSWORD` env vars documented
in apps/android/README.md — never commit a keystore.

## Required upstream runtime artifacts (NOT in git)

Everything below is fetched on demand and gitignored; pins live in
`upstream-pin.toml`, checksums in the repo:

| Artifact | Source | Pin / checksum |
| --- | --- | --- |
| Pojav JRE 17, arm64-v8a | PojavLauncherTeam/android-openjdk-build-multiarch release `jre17-ec28559` → `jre17-arm64-20210825-release.tar.xz` | `c64583ac…d2478b8d` (runtimes/openjdk-mobile/pojav-jre17/SHA256SUMS) |
| Pojav JRE 17, armeabi-v7a | same release → `jre17-arm-20210914-release.tar.xz` | `1c27a6a8…ba316b428` |
| Pojav JRE 17, x86 | same release → `jre17-x86-20220225-release.tar.xz` | `51a51b05…c0ab0658` |
| Pojav JRE 17, x86_64 | same release → `jre17-x86_64-20210825-release.tar.xz` | `ebbdf75a…be26b6e71` |
| Termux OpenJDK 21 (aarch64, secondary) | packages.termux.dev pool `openjdk-21_21.0.13.1_aarch64.deb` | size-verified against the Packages index (MANIFEST.md) |
| gl4es source | github.com/ptitSeb/gl4es | commit `806c8089e60c2a266588f2580a4a3d90452c7b6d` (fetch-gl4es.sh) |

```sh
runtimes/openjdk-mobile/fetch-openjdk.sh   # the 4 Pojav tarballs + Termux deb
tools/build/fetch-gl4es.sh                 # gl4es source tree at pin
```

ELF audits for every vendored artifact (machine class, bionic-only
DT_NEEDED closure, `JNI_CreateJavaVM` export) are recorded in
`runtimes/openjdk-mobile/MANIFEST.md` and the session-4 build log.

## Release delivery (GitHub release asset)

```sh
tools/release/publish-github-release.sh <apk>   # requires GITHUB_TOKEN or gh
```

Creates/updates a GitHub release with the release notes and uploads the APK
as a release asset (never committed into ordinary Git history — the
209 MB binary stays out of the repo). Release notes template:
`tools/release/RELEASE_NOTES-v0.1.0.md`.

## iOS

```sh
tools/build/build-ios.sh    # cargo -> AetherCore.xcframework, xcodegen, xcodebuild
```

First-run notes are in apps/ios/README.md (Swift version nits, safe-area
behavior, simulator vs device).

## Configuration & data locations

* Storage root (app): `<app files dir>/aether` (Android: `filesDir`;
  iOS: Application Support; host CLI: `--root` / `AETHER_HOME`).
* Shipped defaults live in `config/` and are validated by tests
  (`shipped_*_parse` tests in aether-settings / aether-controls).

## Reproducibility (P7)

* `rust-toolchain.toml` pins the compiler; `Cargo.lock` is committed.
* `upstream-pin.toml` pins every upstream reference (Horizon, gl4es,
  Pojav JRE 17 release, Termux JRE 21, xtool, Ristretto).
* Runtime tarballs are checksum-gated before packaging
  (`sha256sum -c SHA256SUMS` inside build-universal-apk.sh).
* Engine preparation inputs are checksum-verified (research-lock.json
  upstream; SHA-1 manifests in aether-version-manager).
