#!/usr/bin/env bash
# Build gl4es (ptitSeb) for all four Android ABIs with the NDK toolchain
# file. Pinned commit in upstream-pin.toml; source vendored on demand by
# fetch-gl4es.sh.
#
# Requirements: Android SDK cmake;3.22.1 + NDK r28c (ANDROID_NDK_HOME).
# Output: apps/android/app/src/main/jniLibs/<abi>/libgl4es.so
set -euo pipefail
cd "$(dirname "$0")/../.."
REPO_ROOT="$PWD"

: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to the NDK r28c path}"
SDK="${ANDROID_HOME:-/home/z/my-project/android-sdk}"
CMAKE="$SDK/cmake/3.22.1/bin/cmake"
NINJA="$SDK/cmake/3.22.1/bin/ninja"
SRC="$REPO_ROOT/native-libraries/gl4es-upstream/gl4es"
[ -f "$SRC/CMakeLists.txt" ] || { echo "ERROR: gl4es source missing — run tools/build/fetch-gl4es.sh" >&2; exit 1; }

JNI_DIR="$REPO_ROOT/apps/android/app/src/main/jniLibs"
for abi in arm64-v8a armeabi-v7a x86 x86_64; do
  echo "==> gl4es $abi"
  # Fresh build dir per ABI: the NDK toolchain caches ANDROID_ABI in
  # CMakeCache.txt and reconfiguring a cached dir for a different ABI
  # silently produces wrong-machine binaries (found by the session-4
  # verification gate — every libgl4es.so came out x86-64).
  build="$REPO_ROOT/native-libraries/gl4es-build/$abi"
  rm -rf "$build"
  mkdir -p "$build/stage"
  (cd "$build" && \
    "$CMAKE" "$SRC" \
      -DCMAKE_BUILD_TYPE=Release -DANDROID=ON -DUSE_ANDROID_LOG=ON \
      -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
      -DANDROID_ABI="$abi" -DANDROID_PLATFORM=android-29 \
      -DCMAKE_INSTALL_PREFIX="$PWD/stage" -G Ninja && \
    "$NINJA" -j"$(nproc)" install)
  find "$build/stage" -name "*.so*" -exec cp {} "$JNI_DIR/$abi/libgl4es.so" \;
  size=$(stat -c%s "$JNI_DIR/$abi/libgl4es.so" 2>/dev/null || echo 0)
  echo "    $JNI_DIR/$abi/libgl4es.so ($size bytes)"
  [ "$size" -gt 0 ] || { echo "ERROR: empty gl4es for $abi" >&2; exit 1; }
done
echo "==> gl4es done (4 ABIs)."
