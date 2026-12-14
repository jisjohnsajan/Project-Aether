#!/usr/bin/env bash
# Build the iOS app: Rust static library -> XCFramework -> Xcode project.
# REQUIRES macOS with Xcode 16+, xcodegen, and the aarch64-apple-ios
# Rust target. This script cannot run on Linux (STATUS.md documents the
# blocker explicitly).
set -euo pipefail
cd "$(dirname "$0")/../.."

command -v xcodegen >/dev/null || { echo "ERROR: xcodegen missing (brew install xcodegen)" >&2; exit 1; }

echo "==> 1/3 aether-ffi static library (aarch64-apple-ios)"
# No default features: the diagnostic harness stays out of the shipped
# library; iOS calls the plain C ABI (no JNI adapter needed).
cargo build --release -p aether-ffi --target aarch64-apple-ios --no-default-features

mkdir -p apps/ios/Libs
# XCFramework from the static library:
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libaether_ffi.a \
    -headers platform/include \
    -output apps/ios/Libs/AetherCore.xcframework

echo "==> 2/3 xcodegen project"
(cd apps/ios && xcodegen generate)

echo "==> 3/3 xcodebuild"
(cd apps/ios && xcodebuild -project Aether.xcodeproj -scheme Aether \
    -destination 'generic/platform=iOS' -configuration Release build)

echo "==> done. Device install/testing on iPhone XR-class hardware is"
echo "    the next verification step (IOS_XR_COMPATIBILITY.md checklist)."
