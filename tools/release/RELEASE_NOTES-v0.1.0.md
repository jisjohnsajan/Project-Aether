# Project Aether — v0.1.0 "M2 in-sandbox" universal APK

First installable universal APK of Project Aether (session 4, 2026-12-14).
It carries, for **all four ABIs** — including both 32-bit ABIs — the Rust
core (`libaether_ffi.so`, Java engine inside), gl4es, and the audited
Pojav OpenJDK 17 runtime as an asset.

## Artifact

| Field | Value |
| --- | --- |
| File | `ProjectAether-universal-0.1.0.apk` |
| Size | 209 082 342 bytes |
| SHA-256 | `a2830ea6edca61aaa97b2cc2c5e2a189df55e86c9ac06f51a1c5e7dd426ed530` |
| Signing | **development-signed only** — APK Signature Scheme v3, cert SHA-256 `879f78c848cc1d853f524e29751dd14e91acea416450f9a7271cd2b9b8a449fc` (`CN=Project Aether Dev, O=Aether, C=US`, RSA 2048) |
| minSdk / targetSdk | 29 (Android 10) / 36 |

Verify after download:

```sh
sha256sum ProjectAether-universal-0.1.0.apk   # must match the SHA-256 above
apksigner verify --print-certs ProjectAether-universal-0.1.0.apk
```

## What this APK contains

Per ABI (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`):
`libaether_ffi.so` (Rust core incl. the ENGINE_JAVA chain),
`libgl4es.so` (desktop-GL translation layer, pinned upstream build), and
`assets/jre/<abi>/jre17.tar.xz` (Pojav OpenJDK 17, ELF-audited,
bionic-only dependencies, `JNI_CreateJavaVM` exported — extracted on
device at first run by `JreInstaller`).

## What is verified vs. what is NOT (read before installing)

**Verified on the build host**: the APK builds, signs and passes the
12/12 per-ABI content gate; the Java engine chain (session start → real
Mojang metadata → classpath → in-process `JNI_CreateJavaVM` → the original
`net.minecraft.client.main.Main`) is live-verified on Java 17 and Java 21
against Minecraft 1.20.1 — the game's own crash report states
*"Is Modded: Probably not"* and the run stops at GLFW window init
(headless boundary).

**NOT verified**: any Android device execution. Title-screen rendering,
gameplay, movement, save, memory/FPS/thermal — all open; the acceptance
script is `docs/android-runbook.md` in the repository. No device
compatibility is claimed. The APK is development-signed; do not
redistribute it as a production artifact.

Full delivery facts: `DELIVERY_REPORT.md` in the repository root.

> Not an official Minecraft product. Not approved by or associated with
> Mojang or Microsoft. The APK ships no Minecraft files — game files come
> from the user's own legally obtained copy.
