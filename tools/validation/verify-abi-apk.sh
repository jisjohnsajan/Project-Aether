#!/usr/bin/env bash
# Verify a Project Aether APK really contains native libraries for all
# four supported ABIs (build prompt: "never call an ARM64-only APK
# universal", "test installation and native library loading for every
# ABI").
#
# Usage: tools/validation/verify-abi-apk.sh <path-to-apk>
set -euo pipefail

APK="${1:?usage: verify-abi-apk.sh <apk>}"
[ -f "$APK" ] || { echo "ERROR: $APK not found" >&2; exit 1; }

EXPECTED_ABIS="arm64-v8a armeabi-v7a x86 x86_64"
fail=0

echo "==> $APK"
for abi in $EXPECTED_ABIS; do
  entry=$(unzip -l "$APK" "lib/$abi/libaether_ffi.so" 2>/dev/null | awk 'NR==4{print $1}')
  if [ -n "$entry" ] && [ "$entry" != "0" ]; then
    echo "    PASS lib/$abi/libaether_ffi.so ($entry bytes)"
  else
    echo "    FAIL lib/$abi/libaether_ffi.so MISSING" >&2
    fail=1
  fi
done

# A native library under a wrong ABI name would also be a silent lie:
if unzip -l "$APK" 2>/dev/null | rg -q "lib/.*/libaether_ffi.so"; then
  found=$(unzip -l "$APK" 'lib/*/libaether_ffi.so' 2>/dev/null | rg -o 'lib/[^/]+/' | sort -u)
  for dir in $found; do
    abi="${dir#lib/; }"
    abi="${dir#lib/}"
    abi="${abi%/}"
    case "$abi" in
      arm64-v8a|armeabi-v7a|x86|x86_64) ;;
      *) echo "    FAIL unexpected ABI directory lib/$abi" >&2; fail=1 ;;
    esac
  done
fi

if [ "$fail" -ne 0 ]; then
  echo "RESULT: FAIL — this APK must not be called universal." >&2
  exit 1
fi
echo "RESULT: PASS — all four ABIs present."
echo "Next: install on an API-29 device/emulator of each ABI and verify"
echo "System.loadLibrary(\"aether_ffi\") + session startup (rule 14)."
