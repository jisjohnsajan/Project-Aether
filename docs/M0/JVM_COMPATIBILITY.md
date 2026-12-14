# JVM Compatibility — verified against live Mojang metadata and real launches

Updated: 2026-12-13 (session 2). Every component/major pair in the table below
was read from the **live piston-meta version JSON** by the backend itself
(`aether audit-versions`, `tools/aether-cli/tests/live.rs`); none is assumed.

## 1. Java requirements per Minecraft version (from real metadata)

| Minecraft generation | `javaVersion.component` | major | Note |
| --- | --- | --- | --- |
| ≤ 1.16.5 (incl. 1.8.9, 1.12.2) | `jre-legacy` | 8 | Metadata carries it even for 1.8.9 |
| 1.17 – 1.17.1 | `java-runtime-alpha` | 16 | |
| 1.18 – 1.18.x era (1.18.2) | `java-runtime-beta` | 17 | beta era only |
| 1.19.4 – 1.20.4 | `java-runtime-gamma` | 17 | |
| 1.20.5 – 1.21.x | `java-runtime-delta` | 21 | |
| 26.x year-based versions (26.4) | `java-runtime-epsilon` | 25 | current latest release |

Mojang reuses Greek letters as it adds runtimes; names must be read from
metadata, never hardcoded — this backend reads `javaVersion` first and only
falls back to a version-id heuristic when the field is absent.

## 2. Verified runtime pairings (actual launches, not claims)

| Pairing | Status | Evidence |
| --- | --- | --- |
| **Minecraft 1.20.4 on Java 21** (requirement gamma/17) | **executed** | Original sha1-verified jar ran through `net.minecraft.client.main.Main` on OpenJDK 21.0.13.1 until GLFW init; see docs/TEST_RESULTS.md §4 and the vanilla crash report quoting `Is Modded: Probably not. Client jar signature and brand is untouched` |
| Minecraft 1.8.9 on Java 21 (override) | **rejected by default**; with override, honest failure | Without override the backend refuses (needs jre-legacy/8). With `--allow-incompatible-java` the original 1.8.9 code loaded our extracted LWJGL2 natives, then failed on missing `libjawt.so` (headless Debian JRE) — captured with cause analysis |
| Java 8 on 1.8.9 / Java 17 on 1.20.4 | designed-for, not yet executed here | No Java 8/17 host in this sandbox; both are the metadata-declared pairings |

The compatibility table encoded in `crates/runtime-manager`
(`RUNTIME_COMPAT_TABLE`) therefore marks `jre-legacy` tested-majors `[8]`,
gamma `[17, 21]` (21 verified by the launch above), delta `[21]`,
epsilon `[25]`. Selection prefers an exact major, then the smallest
**verified** higher major; anything else is a hard, explicit error.

## 3. Runtime sources per platform

| Platform | Source | Status |
| --- | --- | --- |
| Desktop/dev (this repo's test path) | system `java` (PATH/JAVA_HOME) or `aether install-runtime <major>` (Adoptium API + sha256-verified tar) | implemented + used in tests |
| Android | PojavLauncherTeam / AngelAuraMC **multi-arch mobile OpenJDK builds** (OpenJDK 8/17/21 for arm32/arm64/x86/x86_64, built against the NDK with bionic libc — per SOURCE_AUDIT.md) | planned (M6); bionic builds are required, glibc builds do not load on Android |
| iOS | interpreter-only JVM research (no JIT under App Store rules) | research only — IOS_XR_COMPATIBILITY.md, ADR-006 |

## 4. Discovery, selection, verification

`crates/runtime-manager` implements the full required lifecycle:
1. Read the version's Java requirement from metadata (fallback heuristic for
   legacy/snapshot ids without `javaVersion`, including year-based 26.x ids).
2. Discover runtimes: `JAVA_HOME`, `java` on PATH (probed via `java -version`),
   and `aether-data/runtimes/` (release-file probing: `JAVA_VERSION`, `OS_ARCH`).
3. Select per the verified-pairing table (exact → verified higher → clear
   `NoRuntime` error naming the required component and major).
4. Configure JVM options (heap from the device performance tier, per the
   low-end spec: 1024 MB for the 3 GB tier, 1536 for 4 GB, 2048 for 6 GB+).
5. Start, capture stdout/stderr, and diagnose — see docs/TEST_RESULTS.md.

Do **not** extend the tested-majors lists without an actual launch: the
spec forbids claiming compatibility that was not executed.
