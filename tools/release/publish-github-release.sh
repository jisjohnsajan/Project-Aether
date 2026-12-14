#!/usr/bin/env bash
# Publish the universal APK as a GitHub RELEASE ASSET (task: never commit a
# 209 MB binary into ordinary Git history).
#
# Usage:
#   GITHUB_TOKEN=<PAT-with-repo-permissions> \
#     tools/release/publish-github-release.sh <apk> [tag] [release-notes.md]
#
# Defaults: tag v0.1.0, notes tools/release/RELEASE_NOTES-v0.1.0.md.
# Requires: curl, jq. The token needs repo scope (write:packages not needed).
# Idempotent: if the release exists, the script updates notes and re-uploads
# the asset (deleting a same-named stale asset first).
set -euo pipefail

APK="${1:?usage: publish-github-release.sh <apk> [tag] [notes]}"
TAG="${2:-v0.1.0}"
NOTES="${3:-$(dirname "$0")/RELEASE_NOTES-v0.1.0.md}"
REPO="jisjohnsajan/Project-Aether"

: "${GITHUB_TOKEN:?GITHUB_TOKEN must be set (PAT with repo permissions)}"
command -v jq >/dev/null || { echo "ERROR: jq required" >&2; exit 1; }
[ -f "$APK" ] || { echo "ERROR: $APK not found" >&2; exit 1; }
[ -f "$NOTES" ] || { echo "ERROR: release notes $NOTES not found" >&2; exit 1; }

API="https://api.github.com/repos/$REPO"
AUTH="Authorization: token $GITHUB_TOKEN"
ACCEPT="Accept: application/vnd.github+json"
NAME="$(basename "$APK")"
SIZE="$(stat -c%s "$APK")"
SHA256="$(sha256sum "$APK" | cut -d' ' -f1)"

echo "==> target: $REPO tag $TAG, asset $NAME ($SIZE bytes)"
echo "    sha256: $SHA256"

echo "==> checking tag / release"
REL_ID="$(curl -sS -H "$AUTH" -H "$ACCEPT" "$API/releases/tags/$TAG" | jq -r '.id // empty')"
if [ -z "$REL_ID" ]; then
  # create tag (annotated, on current main) + release with notes
  SHA_MAIN="$(curl -sS -H "$AUTH" -H "$ACCEPT" "$API/commits/main" | jq -r '.sha')"
  curl -sS -f -H "$AUTH" -H "$ACCEPT" -X POST "$API/releases" -d @- >/tmp/rel.json <<JSON
{
  "tag_name": "$TAG",
  "target_commitish": "$SHA_MAIN",
  "name": "Project Aether $TAG (M2 in-sandbox universal APK)",
  "body": $(jq -Rs . "$NOTES"),
  "prerelease": true
}
JSON
  REL_ID="$(jq -r '.id' /tmp/rel.json)"
  echo "    release created: id $REL_ID (prerelease)"
else
  echo "    release exists: id $REL_ID — updating notes"
  curl -sS -f -H "$AUTH" -H "$ACCEPT" -X PATCH "$API/releases/$REL_ID" \
    -d "$(jq -n --rawfile body "$NOTES" '{body: $body, prerelease: true}')" >/dev/null
  # remove a stale same-named asset before re-upload
  ASSET_ID="$(curl -sS -H "$AUTH" -H "$ACCEPT" "$API/releases/$REL_ID/assets" \
    | jq -r ".[] | select(.name == \"$NAME\") | .id")"
  if [ -n "$ASSET_ID" ]; then
    curl -sS -f -H "$AUTH" -H "$ACCEPT" -X DELETE "$API/releases/assets/$ASSET_ID" \
      && echo "    removed stale asset $NAME"
  fi
fi

echo "==> uploading $NAME ($SIZE bytes)"
UPURL="https://uploads.github.com/repos/$REPO/releases/$REL_ID/assets?name=$NAME"
UP="$(curl -sS -f -H "$AUTH" -H "$ACCEPT" -H "Content-Type: application/vnd.android.package-archive" \
  --data-binary "@$APK" "$UPURL")"
echo "$UP" | jq -r '"    asset url: \(.browser_download_url)  (\(.size) bytes)"'

echo "==> verifying asset listing"
curl -sS -H "$AUTH" -H "$ACCEPT" "$API/releases/$REL_ID/assets" \
  | jq -r '.[] | "    \(.name)  \(.size) bytes  state=\(.state)"'

echo
echo "PUBLISHED: $REPO releases/tag/$TAG"
echo "  asset   : $NAME ($SIZE bytes)"
echo "  sha256  : $SHA256  (record this in DELIVERY_REPORT.md)"
