#!/usr/bin/env bash
# Produce ProjectAether-universal.apk: native libraries for every
# supported ABI in ONE apk (build prompt requirement 9), then verify.
#
# Requirements: everything in build-android.sh plus JDK 17+ and Gradle
# 8.14+ (generate the wrapper first: `cd apps/android && gradle wrapper
# --gradle-version 8.14`).
set -euo pipefail
cd "$(dirname "$0")/../.."

echo "==> 1/3 native libraries for all ABIs"
tools/build/build-android.sh

echo "==> 2/3 gradle universal release build"
(cd apps/android && ./gradlew assembleUniversalRelease --no-daemon)

echo "==> 3/3 verification"
APK=$(ls apps/android/app/build/outputs/apk/universal/release/*.apk 2>/dev/null | head -n1)
if [ -z "$APK" ]; then
  echo "ERROR: no universal APK produced" >&2
  exit 1
fi
tools/validation/verify-abi-apk.sh "$APK"

echo
echo "Universal APK: $APK"
echo "Signing (development): see apps/android/README.md — release"
echo "signing uses AETHER_KEYSTORE / AETHER_KEYSTORE_ALIAS env vars."
