#!/usr/bin/env bash
# Reproducible signing pipeline for the universal APK (the session-4 recipe).
#
# `./gradlew assembleRelease` produces an UNSIGNED apk (the release
# signingConfig is deliberately a placeholder — see app/build.gradle.kts).
# The session-4 delivery zipaligned + development-signed it with the
# commands below; DELIVERY_REPORT.md records the resulting artifact facts.
#
# Usage:
#   tools/release/sign-apk.sh <unsigned.apk> <out.apk> [keystore]
#
# Keystore (default: aether-dev.keystore in $PWD) is NEVER committed to the
# repo. Create one:
#   keytool -genkeypair -v -keystore aether-dev.keystore -alias aether \
#           -keyalg RSA -keysize 2048 -validity 10000 \
#           -dname "CN=Project Aether Dev, O=Aether, C=US"
# For production signing use AETHER_KEYSTORE / AETHER_KEYSTORE_ALIAS /
# AETHER_KEYSTORE_PASSWORD (apps/android/README.md).
set -euo pipefail

APK_IN="${1:?usage: sign-apk.sh <unsigned.apk> <out.apk> [keystore]}"
APK_OUT="${2:?usage: sign-apk.sh <unsigned.apk> <out.apk> [keystore]}"
KS="${3:-${AETHER_DEV_KEYSTORE:-aether-dev.keystore}}"

BT="${ANDROID_BUILD_TOOLS:-/home/z/my-project/android-sdk/build-tools/35.0.0}"

[ -x "$BT/zipalign" ] || { echo "ERROR: build-tools not found at $BT (set ANDROID_BUILD_TOOLS)" >&2; exit 1; }
[ -f "$KS" ] || { echo "ERROR: keystore $KS not found (see header comment)" >&2; exit 1; }

TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

echo "==> zipalign (16 KiB page alignment)"
"$BT/zipalign" -P 16 -f -p 4 "$APK_IN" "$TMP/aligned.apk"

echo "==> apksigner (development signing, v3 scheme)"
"$BT/apksigner" sign \
  --ks "$KS" --ks-key-alias aether \
  --v3-signing-enabled true \
  --out "$APK_OUT" "$TMP/aligned.apk"

echo "==> verify + print signer certificate"
"$BT/apksigner" verify --print-certs "$APK_OUT"

echo "==> sha256"
sha256sum "$APK_OUT"

echo "Signed: $APK_OUT"
