#!/usr/bin/env bash
# M2 helper: audit the vendored engine dependency tree for
# architecture-specific code, per build prompt section 2 (ABI audit).
# Run after vendoring Horizon; records findings per ABI target.
set -euo pipefail

UPSTREAM="${1:?usage: audit-abi-deps.sh <path-to-vendored-horizon>}"
cd "$(dirname "$0")/../.."

[ -d "$UPSTREAM" ] || { echo "ERROR: $UPSTREAM not found" >&2; exit 1; }

echo "==> architecture-specific code in $UPSTREAM:"
rg -n --type rust 'target_arch|core::arch|asm!|is_x86_feature_detected' "$UPSTREAM" \
  | head -50 || echo "    (none found)"

echo
echo "==> wgpu backend configuration:"
rg -n --type rust 'vulkan|gles|metal' "$UPSTREAM/crates/horizon-client-render/Cargo.toml" \
  || true

echo
echo "==> wasmtime targets (native mod runtime):"
rg -n 'wasmtime' "$UPSTREAM/Cargo.toml" "$UPSTREAM/crates/horizon-mod-wasm/Cargo.toml" 2>/dev/null || true

echo
echo "This audit is informational; each ABI is supported only after"
echo "build-android.sh + verify-abi-apk.sh + on-device load succeed."
