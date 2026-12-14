#!/usr/bin/env bash
# Documentation consistency check (post-M2 cleanup).
# Verifies that current claims in the living docs match the recorded
# session-4 evidence and each other. Historical evidence docs
# (build logs, REPOSITORY_AUDIT.md, M0 audit snapshots, TEST_RESULTS)
# are excluded from the "obsolete claim" checks.
set -euo pipefail
cd "$(dirname "$0")/../.."
REPO="$PWD"
FAIL=0

check() { # check <description> <pattern-greps-ok>
  local desc="$1"; shift
  if "$@"; then echo "  OK    $desc"; else echo "  FAIL  $desc"; FAIL=1; fi
}

echo "== 1. Living docs carry the session-4 numbers =="
check "README states 144 tests"            grep -q "144 tests" README.md
check "BUILDING states 144 tests"          grep -q "144 tests" BUILDING.md
check "STATUS states 144 passed"           grep -q "144 passed" STATUS.md
check "DELIVERY_REPORT states 144"          grep -q "144 passed" DELIVERY_REPORT.md
check "STATUS states 68 suites"            grep -q "68 suites" STATUS.md
check "README distinguishes host vs device tiers" grep -q "Tier 1 — verified on the build host" README.md
check "README says device verification NOT PERFORMED" grep -q "Android device verification: NOT PERFORMED" README.md
check "README says title-screen/gameplay unverified" grep -q "Title-screen rendering and actual gameplay remain unverified" README.md

echo "== 2. Artifact facts agree =="
APK_SHA="a2830ea6edca61aaa97b2cc2c5e2a189df55e86c9ac06f51a1c5e7dd426ed530"
APK_SIZE="209 082 342"
check "DELIVERY_REPORT has APK SHA-256"     grep -q "$APK_SHA" DELIVERY_REPORT.md
check "DELIVERY_REPORT has APK size"        grep -qF "$APK_SIZE" DELIVERY_REPORT.md
check "RELEASE_NOTES has APK SHA-256"       grep -q "$APK_SHA" tools/release/RELEASE_NOTES-v0.1.0.md
check "STATUS has APK size"                 grep -qF "$APK_SIZE" STATUS.md
check "signer cert digest present"         grep -q "879f78c848cc1d853f524e29751dd14e91acea416450f9a7271cd2b9b8a449fc" DELIVERY_REPORT.md
check "v3 dev-signing stated"               grep -q "v3 scheme" DELIVERY_REPORT.md
check "commit 9c3a879 referenced"          grep -q "9c3a87924b7643e3cedefce61548f41ae13319b2" DELIVERY_REPORT.md

echo "== 3. No obsolete claims in living docs =="
for f in README.md BUILDING.md STATUS.md DELIVERY_REPORT.md apps/android/README.md THIRD_PARTY_NOTICES.md; do
  check "$f: no stale 'no APK exists' claim" \
    bash -c "! grep -qE '^[^~]*No APK (artifact|exists)[.,]' $f || grep -q 'RESOLVED' $f"
  check "$f: no stale 135-test current claim" \
    bash -c "! grep -q 'cargo test --workspace[[:space:]]*#[[:space:]]*135' $f"
done
check "BUILDING has no stale 'aethercli' bin"   bash -c "! grep -q 'aethercore.*aethercli' BUILDING.md"
check "BUILDING has correct APK output path"   grep -q "apk/release/app-release-unsigned.apk" BUILDING.md
check "android README no longer claims 'never built'" \
  bash -c "! grep -q 'Nothing here claims to have been built or tested' apps/android/README.md"
check "android README states build host verification" grep -q "HAS been built on the" apps/android/README.md
check "android README still says NOT device-tested" grep -q "NOT been run on any Android" apps/android/README.md

echo "== 4. REPOSITORY_AUDIT preserved as pre-M2 evidence =="
check "REPOSITORY_AUDIT still audits pre-M2 commit 9f7bcb0" \
  bash -c "grep -q 'commit \`9f7bcb0\`' docs/REPOSITORY_AUDIT.md"
check "REPOSITORY_AUDIT unchanged by this cleanup (vs HEAD)" \
  bash -c "git diff --quiet HEAD -- docs/REPOSITORY_AUDIT.md"

echo "== 5. Tooling presence =="
for f in tools/release/sign-apk.sh tools/release/publish-github-release.sh tools/release/RELEASE_NOTES-v0.1.0.md; do
  check "$f exists" test -f "$f"
done
check "scripts are executable" test -x tools/release/sign-apk.sh -a -x tools/release/publish-github-release.sh

echo "== 6. Release-asset policy =="
check "APK is NOT tracked in ordinary git history" \
  bash -c "! git ls-files | grep -qiE '\.apk$'"
check "APK not staged in working tree either" \
  bash -c "! git status --porcelain | grep -qiE '\.apk$'"

echo
[ "$FAIL" -eq 0 ] && echo "CONSISTENCY: ALL CHECKS PASS" || { echo "CONSISTENCY: FAILURES PRESENT"; exit 1; }
