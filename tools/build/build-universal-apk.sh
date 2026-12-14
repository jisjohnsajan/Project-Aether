#!/usr/bin/env bash
# Produce ProjectAether-universal.apk: native libraries for every
# supported ABI in ONE apk (build prompt requirement 9), then verify.
#
# The universal contract (user requirement, session 4): the APK must carry,
# for EVERY ABI it claims (arm64-v8a, armeabi-v7a, x86, x86_64 — 64- AND
# 32-bit):
#   - the Rust native core (libaether_ffi.so, incl. the Java engine chain)
#   - the gl4es desktop-GL compatibility layer (libgl4es.so)
#   - the audited mobile OpenJDK 17 archive as a compressed asset
#     (assets/jre/<abi>/jre17.tar.xz; extracted on device at first run)
#
# Requirements: NDK r28c (ANDROID_NDK_HOME), SDK cmake;3.22.1, JDK 17+,
# Gradle 8.14+ (generate the wrapper first: `cd apps/android && gradle
# wrapper --gradle-version 8.14`).
set -euo pipefail
cd "$(dirname "$0")/../.."
REPO_ROOT="$PWD"

echo "==> 1/4 native libraries for all ABIs (Rust core)"
tools/build/build-android.sh

echo "==> 2/4 graphics compatibility layer (gl4es, 4 ABIs)"
tools/build/build-gl4es.sh

echo "==> 3/4 stage the OpenJDK runtime assets (4 ABIs)"
ASSETS="apps/android/app/src/main/assets/jre"
RUNTIMES="runtimes/openjdk-mobile/pojav-jre17"
declare -A TARFOR=(
  [arm64-v8a]="jre17-arm64-20210825-release.tar.xz"
  [armeabi-v7a]="jre17-arm-20210914-release.tar.xz"
  [x86]="jre17-x86-20220225-release.tar.xz"
  [x86_64]="jre17-x86_64-20210825-release.tar.xz"
)
for abi in arm64-v8a armeabi-v7a x86 x86_64; do
  src="$RUNTIMES/${TARFOR[$abi]}"
  if [ ! -f "$src" ]; then
    echo "    fetching $src"
    (cd "$(dirname "$src")" && ./fetch-openjdk.sh >/dev/null)
  fi
  mkdir -p "$ASSETS/$abi"
  cp "$src" "$ASSETS/$abi/jre17.tar.xz"
  echo "    $ASSETS/$abi/jre17.tar.xz ($(stat -c%s "$ASSETS/$abi/jre17.tar.xz") bytes)"
done
(cd "$RUNTIMES" && sha256sum -c SHA256SUMS >/dev/null) || {
  echo "ERROR: runtime checksum mismatch — refusing to package" >&2
  exit 1
}

echo "==> 4/4 gradle universal release build"
(cd apps/android && ./gradlew assembleRelease --no-daemon)

APK=$(ls apps/android/app/build/outputs/apk/release/*.apk 2>/dev/null | head -n1)
if [ -z "$APK" ]; then
  echo "ERROR: no universal APK produced" >&2
  exit 1
fi
tools/validation/verify-abi-apk.sh "$APK"

echo
echo "Universal APK: $APK"
echo "Signing (development): see apps/android/README.md — release"
echo "signing uses AETHER_KEYSTORE / AETHER_KEYSTORE_ALIAS env vars."
