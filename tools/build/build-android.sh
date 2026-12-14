#!/usr/bin/env bash
# Build the aether-ffi native library for all four Android ABIs.
#
# Requirements (see BUILDING.md):
#   - Rust with targets: aarch64-linux-android armv7-linux-androideabi
#     i686-linux-android x86_64-linux-android
#   - cargo-ndk (cargo install cargo-ndk)
#   - ANDROID_NDK_HOME (or NDK_HOME) pointing at NDK r28c (16 KiB page
#     alignment by default)
#
# Output: apps/android/app/src/main/jniLibs/<abi>/libaether_ffi.so
#
# NOTE (STATUS.md): never ship the diagnostic harness — the distribution
# build uses --no-default-features and enables only android-jni.
set -euo pipefail
cd "$(dirname "$0")/../.."

: "${ANDROID_NDK_HOME:=${NDK_HOME:?Set ANDROID_NDK_HOME (or NDK_HOME) to your NDK r28c path}}"

ABIS=(
  "arm64-v8a:aarch64-linux-android"
  "armeabi-v7a:armv7-linux-androideabi"
  "x86_64:x86_64-linux-android"
  "x86:i686-linux-android"
)

JNI_DIR="apps/android/app/src/main/jniLibs"
mkdir -p "$JNI_DIR"

for entry in "${ABIS[@]}"; do
  abi="${entry%%:*}"
  target="${entry##*:}"
  echo "==> building libaether_ffi.so for $abi ($target)"
  cargo ndk -t "$target" -o "$JNI_DIR/$abi" build --release \
      -p aether-ffi --no-default-features --features android-jni
done

echo "==> native libraries:"
for entry in "${ABIS[@]}"; do
  abi="${entry%%:*}"
  so="$JNI_DIR/$abi/libaether_ffi.so"
  size=$(stat -c%s "$so" 2>/dev/null || echo 0)
  echo "    $so  ($size bytes)"
  if [ "$size" -le 0 ]; then
    echo "ERROR: empty or missing library for $abi" >&2
    exit 1
  fi
done
echo "==> done. Next: tools/build/build-universal-apk.sh"
