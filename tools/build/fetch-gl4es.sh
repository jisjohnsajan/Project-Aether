#!/usr/bin/env bash
# Vendor the gl4es upstream source at the pinned commit (upstream-pin.toml).
# The source tree is intentionally NOT committed to git (104 MB); this script
# makes the build reproducible.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p native-libraries/gl4es-upstream
cd native-libraries/gl4es-upstream
if [ -d gl4es/.git ]; then
  echo "gl4es source present at $(cd gl4es && git rev-parse HEAD)"
  exit 0
fi
git clone https://github.com/ptitSeb/gl4es
cd gl4es
git checkout -q 806c8089e60c2a266588f2580a4a3d90452c7b6d
echo "gl4es vendored at $(git rev-parse HEAD) (pinned)"
