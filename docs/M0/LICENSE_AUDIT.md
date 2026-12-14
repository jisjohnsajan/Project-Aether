# M0 — License Audit

Date: 2026-12-13 · Governing policy: MTS-001 §16 / ADR-010.

## Summary table

| Component | License | Aether's use | Constraints |
| --- | --- | --- | --- |
| **Aether original code** (this repo, all `aether-*` crates, apps, docs) | MIT (LICENSE) | — | Attribution preserved; no proprietary content. |
| **Horizon** (github.com/horizon-rust/horizon) | LGPL-3.0-or-later for original work; MIT for pre-2026 merges (e.g. the Starling-derived `android_runtime.rs` remains MIT per its header) | Engine A, integrated in milestone M2 through the adapter, at pin `4613547e` | LGPL: we link it in a combined work and we ship complete source + build scripts (this repo + `tools/build/*`), satisfying relinking obligations. Upstream attribution stays in THIRD_PARTY_NOTICES.md. |
| **Starling** (github.com/starling-client/starling) | PolyForm Shield 1.0 + Starling Additional Terms (new code) — source-available, **not** OSS | **Reference only.** Zero lines of Starling code in this repository. | We treat its README/releases as engineering documentation. The build prompt's "Starling is a technical reference, not our product UI specification" is enforced by not copying anything at all. |
| **Ristretto** (theseus-rs/ristretto) | Apache-2.0 OR MIT | Research candidate for Engine B | Permissive; include in THIRD_PARTY_NOTICES.md if adopted. |
| serde / serde_json / toml / thiserror / sha1 / sha2 / hex / tracing / tracing-subscriber / jni crate | MIT OR Apache-2.0 (dual) | Direct dependencies (Category A adopt) | Permissive; standard notices required at release. |
| **Minecraft assets & code** | Proprietary — Mojang/Microsoft, Minecraft EULA | **Never bundled, never redistributed, never generated.** User-owned files only (MTS-001 §10). | App displays "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft." (About screens, both apps). Repo's `.gitignore` + review block game files and prepared resources. |

## Rules written into the repo

1. **No proprietary game files in git** — `.gitignore` covers `*.jar`,
   `game-files/`, `.local/` (prepared output), jniLibs build outputs.
2. **No GPL-only code enters our original code** — anything we author is
   MIT; anything GPL/LGPL stays quarantined in `engine-native/` adapter
   boundaries with notices.
3. **LGPL linking strategy (ADR-002)**: the adapter approach keeps
   Horizon replaceable; when vendored, we build it from source in the
   open and ship build scripts — the LGPL-compliant way to statically
   link into a combined work.
4. **Trademark discipline**: the app is branded "Aether" everywhere;
   "Minecraft: Java Edition" appears only as factual product copy; no
   Minecraft-derived visual assets; Mojang's brand guidelines are the
   reference for what we avoid.
5. **Secrets**: credentials never enter logs (tested in `aether-logging`);
   platform keystores hold them on devices.

## Open items

* A per-crate license scan (`cargo deny` / `cargo about`) belongs in CI
  once an SPDX inventory is needed for release (M3+). Not run in this
  sandbox; direct dependencies above were individually verified on
  crates.io as MIT OR Apache-2.0 dual-licensed.
* App Store / Play Store review terms for user-owned game file flows are
  a legal-review item before any public release channel (ADR-010 records
  the decision to keep experimental and stable channels separate).
