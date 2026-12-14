# Mobile OpenJDK runtimes — vendored manifest (session 4, M2)

Fetched by `fetch-openjdk.sh`; verified by direct inspection (this session,
tools: `tar`, `readelf`, `dpkg-deb`). Tarballs stay OUT of git; this manifest
plus SHA256SUMS make the vendoring reproducible.

## Primary runtime — PojavLauncherTeam JRE 17 (all four ABIs)

Upstream: github.com/PojavLauncherTeam/android-openjdk-build-multiarch
Release tag: `jre17-ec28559` (source git `ec285598849a`, matching each
`release` file inside the archives).

| Artifact | ABI | ELF class/machine | libjvm.so NEEDED | JNI_CreateJavaVM exported |
| --- | --- | --- | --- | --- |
| jre17-arm64-20210825-release.tar.xz | arm64-v8a | ELF64 AArch64 | libm, libdl, libc (bionic only) | yes (GLOBAL FUNC) |
| jre17-arm-20210914-release.tar.xz | armeabi-v7a | ELF32 ARM | libm, libdl, libc (bionic only) | yes (GLOBAL FUNC) |
| jre17-x86-20220225-release.tar.xz | x86 | ELF32 Intel 80386 | libm, libdl, libc (bionic only) | yes (GLOBAL FUNC) |
| jre17-x86_64-20210825-release.tar.xz | x86_64 | ELF64 x86-64 | libm, libdl, libc (bionic only) | yes (GLOBAL FUNC) |

Release-file facts: JAVA_VERSION="17", OS_NAME="Linux", OS_ARCH per ABI.
Layout: `{bin,conf,legal,lib,man,release}` with `lib/server/libjvm.so`.

**Why 17 is the right default for M2**: Minecraft 1.20.1's metadata
requires `java-runtime-gamma` = Java 17 (Mojang's compatibility table; see
docs/M0/JVM_COMPATIBILITY.md). Every ABI — including BOTH 32-bit ABIs
(armeabi-v7a ARM, x86 i386) — therefore has a genuine, audited Java 17
runtime with a bionic-only dependency closure.

## Secondary runtime — Termux OpenJDK 21 (aarch64 only)

Package: `openjdk-21` 21.0.13.1 aarch64 from packages.termux.dev.
Release file: JAVA_VERSION="21.0.13.1", OS_ARCH="aarch64".
`lib/server/libjvm.so` exports `JNI_CreateJavaVM@@SUNWprivate_1.1`.
EXTRA dependencies vs Pojav (from its DT_NEEDED):
`libandroid-shmem.so`, `libandroid-spawn.so` (Termux shims), plus
`libc/libdl/libm`. Those two shims and their termux-package closure are
available from the same repo; when bundling JRE 21 into an APK, they must
be shipped alongside (documented in the Android runbook; NOT bundled in the
session-4 PoC APK — the PoC carries the dependency-clean Pojav JRE 17).

Java 21 on the OTHER ABIs: upstream has no 32-bit Java 21 Android build
(Pojav's newer JREs live on the maven.pojavlauncherd.net repo, unreachable
from this sandbox; Termux ships aarch64 only). This is an honest
availability limitation, not a defect of ours: 32-bit devices run MC 1.20.1
on Java 17 — which is exactly Mojang's requirement for that version.

## Integrity

See `SHA256SUMS` (release tarballs). The openjdk-21.deb is verified by
re-downloading against the Packages index entry
(pool/main/o/openjdk-21/openjdk-21_21.0.13.1_aarch64.deb, size 106019064).

## Runtime selection (version-specific, per ADR-012)

- MC 1.20.1 → JRE 17 (Pojav, all ABIs) — default PoC target.
- MC versions needing 21+ (1.20.5+) → Termux JRE 21 (aarch64 only today),
  with the shim-lib closure; other ABIs blocked on upstream availability.
- The Android app extracts the selected JRE from APK assets at first run
  (runbook: docs/android-runbook.md) and points the engine at it via
  AETHER_LIBJVM.
