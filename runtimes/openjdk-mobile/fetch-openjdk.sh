#!/usr/bin/env bash
# Fetch the pinned mobile OpenJDK runtimes into this directory (reproducible
# vendoring; the tarballs are intentionally NOT committed to git — see
# MANIFEST.md and .gitignore).
#
# Primary runtime (all four ABIs, bionic-only dependency closure):
#   PojavLauncherTeam/android-openjdk-build-multiarch release jre17-ec28559
# Secondary (aarch64 only, Java 21, needs the termux shim libs):
#   Termux package openjdk-21 21.0.13.1 aarch64
set -euo pipefail
cd "$(dirname "$0")"

BASE="https://github.com/PojavLauncherTeam/android-openjdk-build-multiarch/releases/download/jre17-ec28559"
FILES=(
  jre17-arm-20210914-release.tar.xz
  jre17-arm64-20210825-release.tar.xz
  jre17-x86-20220225-release.tar.xz
  jre17-x86_64-20210825-release.tar.xz
)
for f in "${FILES[@]}"; do
  [ -f "$f" ] || curl -sSL -o "$f" "$BASE/$f"
done
sha256sum -c SHA256SUMS

# Termux OpenJDK 21 (aarch64). Repo layout: pool path per the Packages index.
TURL="https://packages.termux.dev/apt/termux-main/pool/main/o/openjdk-21/openjdk-21_21.0.13.1_aarch64.deb"
[ -f ../termux-jre21/openjdk-21.deb ] || {
  mkdir -p ../termux-jre21
  curl -sSL -o ../termux-jre21/openjdk-21.deb "$TURL"
}
echo "OK: runtimes fetched. Extract layouts + audits: MANIFEST.md."
