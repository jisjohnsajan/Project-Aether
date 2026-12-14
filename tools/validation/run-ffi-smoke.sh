#!/usr/bin/env bash
# Compile and run the C ABI smoke test against the release cdylib.
# Requires: gcc, the Rust release build of aether-ffi
# (cargo build --release -p aether-ffi).
set -euo pipefail
cd "$(dirname "$0")/../.."

gcc -std=c11 -Wall -Wextra -I platform/include \
    tools/validation/ffi_smoke.c \
    -L target/release -l aether_ffi -lpthread -ldl \
    -o target/ffi_smoke

LD_LIBRARY_PATH=target/release ./target/ffi_smoke
