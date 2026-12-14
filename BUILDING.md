# BUILDING

## Toolchain matrix

| Target | Requirements | Status |
| --- | --- | --- |
| Host core (Linux/macOS) | Rust 1.100.1 (rust-toolchain.toml pins it) | **built + tested here** |
| Android app | Android SDK (platform 36, build-tools 35.0.0), NDK r28c, JDK 17+ (Gradle), Gradle 8.14+, cargo-ndk, Rust targets: aarch64/armv7/i686/x86_64 `-linux-android` | scripted, not run here (no SDK) |
| Android engine (M2) | the above + JDK 25 (horizon-prepare), Python 3.10+, vendored upstream at pin | pending |
| iOS app | macOS + Xcode 16+, XcodeGen, Rust `aarch64-apple-ios` target | scripted, not run here (no macOS) |

## Host (verification path used in this repo)

```sh
cargo build --workspace
cargo test --workspace                       # 81 tests
cargo run -p aether-core --bin aethercli selftest
cargo run -p aether-core --bin aethercli doctor --root /tmp/aether
./tools/validation/run-ffi-smoke.sh         # C ABI from real C code
./tools/validation/cross-check.sh           # cargo check x 5 mobile targets
```

## Android universal APK

```sh
# once: gradle wrapper generation (the repo ships no wrapper jar)
cd apps/android && gradle wrapper --gradle-version 8.14 && cd ../..

tools/build/build-universal-apk.sh          # 4 ABIs + gradle + verification
tools/validation/verify-abi-apk.sh apps/android/app/build/outputs/apk/universal/release/*.apk
```

The build script (order matters):

1. For each ABI: `cargo ndk -t <target> -o jniLibs/<abi> build --release
   -p aether-ffi --no-default-features --features android-jni`
   (16 KiB page alignment flags included; diagnostic harness compiled
   OUT of the distribution .so).
2. Copy `libaether_ffi.so` into `apps/android/app/src/main/jniLibs/<abi>/`.
3. `./gradlew assembleUniversalRelease` (no splits — one universal APK).
4. `verify-abi-apk.sh` unzips the APK and fails unless all four
   `lib/<abi>/libaether_ffi.so` entries exist with nonzero size.

Development signing: debug builds sign automatically; release signing
expects `AETHER_KEYSTORE`/`AETHER_KEYSTORE_ALIAS`/`AETHER_KEYSTORE_PASSWORD`
env vars (documented in apps/android/README.md — never commit a keystore).

## iOS

```sh
tools/build/build-ios.sh    # cargo -> AetherCore.xcframework, xcodegen, xcodebuild
```

First-run notes are in apps/ios/README.md (Swift version nits, safe-area
behavior, simulator vs device).

## Configuration & data locations

* Storage root (app): `<app files dir>/aether` (Android: `filesDir`;
  iOS: Application Support; host CLI: `--root`).
* Shipped defaults live in `config/` and are validated by tests
  (`shipped_*_parse` tests in aether-settings / aether-controls).

## Reproducibility (P7)

* `rust-toolchain.toml` pins the compiler.
* `upstream-pin.toml` pins every upstream reference (Horizon commit,
  Ristretto version).
* `Cargo.lock` is committed.
* Engine preparation inputs are checksum-verified (research-lock.json
  upstream; SHA-1 manifests in aether-version-manager).
