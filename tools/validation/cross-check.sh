#!/usr/bin/env bash
# Cross-compile checks: the whole core must `cargo check` cleanly for
# every mobile target (compilation evidence — NOT device compatibility,
# build prompt rule 14).
set -euo pipefail
cd "$(dirname "$0")/../.."

# Local sandbox toolchain (if present) takes precedence; on a normal host
# the system rustup on PATH is used.
TOOLCHAIN_BIN="/home/z/my-project/toolchain/cargo/bin"
if [ -d "$TOOLCHAIN_BIN" ]; then
  export RUSTUP_HOME="/home/z/my-project/toolchain/rustup"
  export CARGO_HOME="/home/z/my-project/toolchain/cargo"
  export PATH="$TOOLCHAIN_BIN:$PATH"
fi

command -v cargo >/dev/null || { echo "ERROR: cargo not found" >&2; exit 1; }

TARGETS=(
  aarch64-linux-android
  armv7-linux-androideabi
  i686-linux-android
  x86_64-linux-android
  aarch64-apple-ios
)

fail=0
for t in "${TARGETS[@]}"; do
  if cargo check --workspace --target "$t" >/dev/null 2>&1; then
    echo "PASS $t"
  else
    echo "FAIL $t"
    fail=1
  fi
done

# the JNI adapter must also cross-check for Android
if cargo check -p aether-ffi --target aarch64-linux-android \
     --no-default-features --features android-jni >/dev/null 2>&1; then
  echo "PASS aether-ffi android-jni (aarch64-linux-android)"
else
  echo "FAIL aether-ffi android-jni (aarch64-linux-android)"
  fail=1
fi

exit $fail
