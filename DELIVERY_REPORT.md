# DELIVERY REPORT — session 4 (M2 in-sandbox), universal APK v0.1.0

Date: 2026-12-14 · Repository: github.com/jisjohnsajan/Project-Aether

> **Session-5 addendum (same date, later):** v0.1.0's reported symptom
> "Engine not bundled … does not include libaether_ffi.so" was investigated
> on the exact published bits and root-caused to an app-side misrouting +
> misdiagnosis (NOT missing libraries). Corrected release candidate:
> **v0.1.1-rc1** — investigation log
> `docs/build-logs/2026-12-14-session5-v0.1.0-investigation.md`, release
> notes `tools/release/RELEASE_NOTES-v0.1.1-rc1.md`.
>
> **v0.1.1-rc1 PUBLISHED (session 5):**
> https://github.com/jisjohnsajan/Project-Aether/releases/tag/v0.1.1-rc1
> — release id 481155018, prerelease, target_commitish `b3a9fdf` (the fix
> commit, now on origin/main). Asset `ProjectAether-universal-0.1.1-rc1.apk`,
> 209 102 822 bytes; GitHub's own asset digest
> `sha256:5cdbcc43f8be3f3f3ba35bb97a07cec31c822cb3dc7de5952ea3ed613ea9dd98`
> matches the locally gated artifact exactly. Independent post-publication
> verification: hardened `tools/validation/verify-abi-apk.sh` → PASS;
> `apksigner verify` → Verifies (v3, new dev cert `7a232644…`); download
> endpoint 302 → 200 with content-length 209102822. Still NOT
> device-verified — the RC awaits `docs/android-runbook.md` acceptance;
> v0.1.0 remains published below with its checksum unchanged.

## 1. Commit

| Field | Value |
| --- | --- |
| M2 implementation commit (produced the APK) | **`9c3a87924b7643e3cedefce61548f41ae13319b2`** — "M2 in-sandbox: ENGINE_JAVA live-verified, mobile OpenJDK bundled, first universal APK (built+signed+verified)" |
| Documentation + release-delivery commit (adds this report) | **`255dacd`** — "Post-M2 documentation and release-delivery cleanup (no working-code changes)" |
| Release-record commit (publication URLs in §8) | **`8b7f958`** — "Release v0.1.0 published: record release/asset URLs in delivery docs" |

All three are on `origin/main` of github.com/jisjohnsajan/Project-Aether.

## 2. Primary artifact

| Field | Value |
| --- | --- |
| File | `ProjectAether-universal-0.1.0.apk` |
| Size | **209 082 342 bytes** (1072 files, 3 dex) |
| SHA-256 | **`a2830ea6edca61aaa97b2cc2c5e2a189df55e86c9ac06f51a1c5e7dd426ed530`** |
| Build | Gradle 8.14 / AGP 8.13.2 / JDK 21, `./gradlew assembleRelease` → BUILD SUCCESSFUL; zipaligned (16 KiB page size) |
| Version | versionCode 1, versionName 0.1.0, minSdk 29 (Android 10), targetSdk 36, universal (no ABI splits) |

## 3. Development-signing status

**Development-signed only. Not release-signed. Not for distribution.**

Verified fresh with `apksigner verify --print-certs`:

```
Verifies
Verified using v3 scheme (APK Signature Scheme v3): true
Number of signers: 1
Signer #1 certificate DN: CN=Project Aether Dev, O=Aether, C=US
Signer #1 certificate SHA-256 digest: 879f78c848cc1d853f524e29751dd14e91acea416450f9a7271cd2b9b8a449fc
Signer #1 key algorithm: RSA, 2048 bits
```

The dev keystore lives outside the repository and is never committed.
`assembleRelease` itself emits an unsigned APK (release signingConfig is a
deliberate placeholder); the zipalign + dev-sign pipeline is scripted and
reproducible as `tools/release/sign-apk.sh`. Production signing uses the
`AETHER_KEYSTORE` / `AETHER_KEYSTORE_ALIAS` / `AETHER_KEYSTORE_PASSWORD`
env vars documented in `apps/android/README.md`.

## 4. Four-ABI verification results

`tools/validation/verify-abi-apk.sh` — re-run against the delivered APK
today: **PASS, all 12 entries** (per ABI: Rust core + gl4es + JRE 17
asset), plus the unexpected-ABI detector (0 found):

| ABI | libaether_ffi.so | libgl4es.so | assets/jre/<abi>/jre17.tar.xz |
| --- | --- | --- | --- |
| arm64-v8a | PASS, 2 804 360 B | PASS, 4 813 120 B | PASS, 38 065 004 B |
| armeabi-v7a (32-bit) | PASS, 1 924 896 B | PASS, 3 496 416 B | PASS, 37 378 360 B |
| x86 (32-bit) | PASS, 2 903 240 B | PASS, 3 559 748 B | PASS, 37 930 912 B |
| x86_64 | PASS, 2 742 296 B | PASS, 4 443 040 B | PASS, 39 230 848 B |

Every packaged `.so` was additionally machine-verified by `readelf -h`
(ELF class + machine per ABI — see the session-4 build log §2.4), and the
bundled JRE tarballs are the Pojav OpenJDK 17 builds audited in
`runtimes/openjdk-mobile/MANIFEST.md` (bionic-only dependency closure,
`JNI_CreateJavaVM` exported). **On-device** `System.loadLibrary` per ABI
is NOT verified (see §7).

## 5. Test results (host)

`cargo test --workspace` (session-4 log §2.1):

* **68 test suites, 144 passed, 0 failed** (137 from sessions 1–3 + 7 new
  from the `aether-java-engine` crate).
* One environmental flake, documented honestly:
  `game-lifecycle::captures_output_and_exit_code` failed once under full
  parallel load (2-core reader race), then passed 3/3 in isolation and in
  every subsequent full run — load-induced, not a regression; code
  untouched (no-rewrite rule).
* Live tests (real network, real JDKs — same log):
  `AETHER_LIVE=1 cargo test -p aether-java-engine` passes on Java 21
  **and** Java 17; `cargo test -p aether-cli --test live -- --ignored`
  3/3 (real Mojang manifest incl. current java-runtime components).

## 6. Exact host-side JVM verification boundary

What IS verified (host, Debian 13 x86_64, headless):

* The full chain **ENGINE_JAVA session start → Mojang 1.20.1 metadata →
  53-entry SHA-1-verified classpath → in-process `JNI_CreateJavaVM` →
  the original unmodified `net.minecraft.client.main.Main`** — executed
  twice: on system **Java 21** (21.0.13.1 Debian) and on Temurin
  **Java 17** (17.0.21.1, Mojang's required runtime for 1.20.1, selected
  via `AETHER_LIBJVM`; installed after the fixed Adoptium API URL).
* In both runs the game's **own crash report** records
  `Minecraft Version: 1.20.1`, `Launched Version: 1.20.1`,
  `Backend library: LWJGL version 3.3.1 build 7`, `Setting user: Player`
  (authlib offline), and — in Mojang's own words —
  **"Is Modded: Probably not. Client jar signature and brand is
  untouched"**.
* The run then terminates **exactly at desktop-GL window creation**
  (`java.lang.IllegalStateException: Failed to initialize GLFW … at
  net.minecraft.client.main.Main.main`): the documented headless-host
  boundary. Nothing beyond window init — no title screen, no rendering,
  no gameplay — is claimed anywhere in this repository.
* Harness detail: the live test drives the engine in a child process
  because the vanilla client calls `System.exit` (Pojav model, ADR-012).

What is NOT verified: the same chain on an Android device, on Android 10
(API 29), with the bundled mobile OpenJDK, gl4es, a real surface, touch
input, movement, saving, or thermal behavior. Host evidence is not device
evidence.

## 7. Outstanding Android device acceptance criteria (all OPEN)

The acceptance script is `docs/android-runbook.md`; M2 stays OPEN until
each item below produces on-device evidence (no device and no emulator
existed in the build sandbox — no `/dev/kvm`):

1. **§0 Install + startup**: `adb install` of this APK on an Android 10
   (API 29) device; `JreInstaller` extracts the JRE (crc32 log marker);
   `System.loadLibrary("aether_ffi")` succeeds per ABI; engines listed
   incl. engine id 1.
2. **§1 JNI_CreateJavaVM in the app process**: Java-engine session start
   from the app UI; logcat markers `java-engine: hosting 1.20.1` +
   `JVM hosted in-process (java.version=17)`; clean process exit via the
   `System.exit` path without tombstone.
3. **§2 Android 10 / API 29**: identical flow on a physical Android 10
   device; record exact device model + build fingerprint.
4. **§3 32-bit on 64-bit-capable chip**: same evidence on an armeabi-v7a
   (or x86) install — the reason both 32-bit ABIs are bundled.
5. **§4 Game-file side-load**: adb push of the CLI-prepared,
   SHA-1-verified 1.20.1 tree; original `Main` invoked on device.
6. **§5 The 9-point gameplay list** — all currently open, in order:
   app starts; JVM initializes in-process; original classes load;
   **graphics initialize (surface/GLFW bridge — not built yet, ADR-013
   open work)**; **title screen appears**; a world loads; player movement
   via touch; world saving; clean shutdown — then memory/FPS/frame-time/
   thermal telemetry collected per tier (3/4/6 GB) over 20–30 min runs.
7. **Rendering remains unverified by evidence**: gl4es is bundled and
   compiled; no on-GPU rendering has been observed from this stack.

Every run must attach `adb logcat -d > m2-device-<date>.log` evidence
under `docs/build-logs/`; failures record their exact stack trace — the
runbook exists so failures are precise, not hidden.

## 8. Release asset publication — PUBLISHED

The APK is published as a **GitHub release asset** — never committed into
ordinary Git history (the 209 MB binary stays out of the repo; its SHA-256
and signing digest are recorded in §2/§3 and in
`tools/release/RELEASE_NOTES-v0.1.0.md`, which also documents the
verify-after-download commands).

| Field | Value |
| --- | --- |
| Release | https://github.com/jisjohnsajan/Project-Aether/releases/tag/v0.1.0 (id 481111263, marked **prerelease**) |
| Asset | https://github.com/jisjohnsajan/Project-Aether/releases/download/v0.1.0/ProjectAether-universal-0.1.0.apk |
| Asset size | 209 082 342 bytes, state `uploaded` |
| SHA-256 (GitHub's own asset digest) | `a2830ea6edca61aaa97b2cc2c5e2a189df55e86c9ac06f51a1c5e7dd426ed530` — matches §2 exactly |
| Notes body | `tools/release/RELEASE_NOTES-v0.1.0.md` (artifact facts, verify commands, verified/not-verified boundary, trademark disclaimer) |

Independent verification (2026-12-14, post-publication):

```text
GET /releases/tags/v0.1.0 → tag v0.1.0, prerelease, 1 asset:
  ProjectAether-universal-0.1.0.apk, 209082342 bytes, state=uploaded,
  digest sha256:a2830ea6edca61aaa97b2cc2c5e2a189df55e86c9ac06f51a1c5e7dd426ed530
GET .../releases/download/v0.1.0/ProjectAether-universal-0.1.0.apk
  → HTTP 302 → 200, content-length 209082342
```

Re-publication (if ever needed) is one idempotent command — the script
updates notes and replaces a stale asset:

```sh
GITHUB_TOKEN=<token> tools/release/publish-github-release.sh \
  ProjectAether-universal-0.1.0.apk v0.1.0
```
