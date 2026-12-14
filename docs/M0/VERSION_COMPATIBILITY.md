# Version Compatibility — generated from live Mojang metadata

Updated: 2026-12-13. This table is **produced by the backend** from the real
piston-meta manifest + per-version JSON (Linux/x86_64 platform model,
`aether audit-versions`):

| Version | Type | Args | Java component | Java major | Main class | Asset index | Artifacts | natives-linux |
|---|---|---|---|---|---|---|---|---|
| 1.8.9 | release | old | jre-legacy | 8 | net.minecraft.client.main.Main | 1.8 | 31 | 2 |
| 1.12.2 | release | old | jre-legacy | 8 | net.minecraft.client.main.Main | 1.12 | 33 | 3 |
| 1.16.5 | release | new | jre-legacy | 8 | net.minecraft.client.main.Main | 1.16 | 41 | 8 |
| 1.17.1 | release | new | java-runtime-alpha | 16 | net.minecraft.client.main.Main | 1.17 | 44 | 8 |
| 1.18.2 | release | new | java-runtime-beta | 17 | net.minecraft.client.main.Main | 1.18 | 44 | 8 |
| 1.19.4 | release | new | java-runtime-gamma | 17 | net.minecraft.client.main.Main | 3 | 52 | 0 |
| 1.20.4 | release | new | java-runtime-gamma | 17 | net.minecraft.client.main.Main | 12 | 52 | 0 |
| 1.20.5 | release | new | java-runtime-delta | 21 | net.minecraft.client.main.Main | 16 | 56 | 0 |
| 1.21.1 | release | new | java-runtime-delta | 21 | net.minecraft.client.main.Main | 17 | 56 | 0 |
| 26.4 | release | new | java-runtime-epsilon | 25 | net.minecraft.client.main.Main | 36 | 67 | 0 |
| 26.4.1-rc-1 | snapshot | new | java-runtime-epsilon | 25 | net.minecraft.client.main.Main | 36 | 67 | 0 |

Manifest totals at audit time: **932 versions** (104 releases, 767 snapshots,
26 old_beta, 35 old_alpha); latest release `26.4`, latest snapshot
`26.4.1-rc-1` (Minecraft now uses year-based version ids).

## What the backend supports (verified)

* **Both metadata generations**: old (`minecraftArguments` template — 1.12.2
  and older) and new (`arguments.game`/`arguments.jvm` with rule objects and
  feature gates — 1.13+). Both produce exact official-launcher-shaped
  commands; the 1.20.4 command line is recorded in docs/TEST_RESULTS.md §3.
* **Rule evaluation** per platform (os name, os arch, feature flags),
  including the Windows/macOS-only exclusions seen above (36 libraries are
  skipped for Linux on 1.20.4).
* **Two natives models**:
  * ≤ 1.16.5: `natives` map + classifier jars → downloaded, SHA-1 verified,
    **extracted** (1.8.9: 6 `.so` files, with extract-exclusion rules).
  * 1.19.4+: natives ship as rule-gated **classpath artifacts**
    (`…:natives-linux`) — no extraction needed; both models are understood
    and the pre-flight accepts either.
* **Asset indexes** (id + sha1 + objects with per-object sha1) — index
  downloaded and verified; object download is implemented
  (`prepare --assets`) but not exercised in the smoke runs (not needed before
  first render).

## Prepared and launched (executed, not claimed)

| Version | Prepared | Launched (original jar) |
| --- | --- | --- |
| 1.20.4 | 52 libraries + client jar, 79.8 MB, all SHA-1 verified, 0 failures | Yes — through `net.minecraft.client.main.Main` on Java 21; stopped at GLFW init (headless host) with full diagnostics |
| 1.8.9 | 31 artifacts + 2 native jars extracted (6 `.so`), 21.8 MB, 0 failures | Attempted; correctly gated to Java 8 (no compatible runtime on host) |

Not yet executed on-device: everything requiring the Android graphics/input
bridge (milestone M3+). No compatibility beyond the table above is claimed.
