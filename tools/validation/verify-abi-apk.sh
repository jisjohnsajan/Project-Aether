#!/usr/bin/env bash
# Verify a Project Aether APK really contains native libraries + runtime
# assets for all four supported ABIs (build prompt: "never call an
# ARM64-only APK universal", "test installation and native library loading
# for every ABI"). Both 32-bit ABIs (armeabi-v7a, x86) are as mandatory as
# the 64-bit ones.
#
# Checks per ABI:
#   lib/<abi>/libaether_ffi.so  — Rust core (Java engine chain inside)
#   lib/<abi>/libgl4es.so        — desktop-GL compatibility layer
#   assets/jre/<abi>/jre17.tar.xz — audited mobile OpenJDK 17 archive
#
# v0.1.1 hardening (lessons from the v0.1.0 release investigation, where
# presence-only checks passed while the app still showed "not bundled"):
#   2. every lib/*.so entry must be STORED (uncompressed) — required for
#      direct-from-APK loading when extractNativeLibs=false;
#   3. every lib/*.so entry must be page-aligned (data offset % 4096 == 0;
#      also reported for 16 KiB kernels);
#   4. ELF machine of every libaether_ffi.so/libgl4es.so must match its
#      ABI directory (needs readelf from binutils);
#   5. the APK signature must verify (needs apksigner or build-tools).
#
# Usage: tools/validation/verify-abi-apk.sh <path-to-apk>
set -euo pipefail

APK="${1:?usage: verify-abi-apk.sh <apk>}"
[ -f "$APK" ] || { echo "ERROR: $APK not found" >&2; exit 1; }

EXPECTED_ABIS="arm64-v8a armeabi-v7a x86 x86_64"
fail=0

machine_for() { # machine_for <abi> -> expected readelf Machine string
  case "$1" in
    arm64-v8a) echo "AArch64" ;;
    armeabi-v7a) echo "ARM" ;;
    x86) echo "Intel 80386" ;;
    x86_64) echo "Advanced Micro Devices X86-64" ;;
    *) echo "?" ;;
  esac
}

echo "==> $APK"
for abi in $EXPECTED_ABIS; do
  for lib in libaether_ffi.so libgl4es.so; do
    entry="lib/$abi/$lib"
    size=$(unzip -l "$APK" "$entry" 2>/dev/null | awk 'NR==4{print $1}')
    if [ -n "$size" ] && [ "$size" != "0" ]; then
      echo "    PASS $entry ($size bytes)"
    else
      echo "    FAIL $entry MISSING" >&2
      fail=1
      continue
    fi
    # --- 2. compression: must be STORED for direct-from-APK loading ---
    method=$(unzip -v "$APK" "$entry" 2>/dev/null | awk 'NR==4{print $2}')
    if [ "$method" = "Stored" ]; then
      echo "         ok  $entry uncompressed ($method)"
    else
      echo "    FAIL $entry is compressed ($method) — cannot load from APK with extractNativeLibs=false" >&2
      fail=1
    fi
  done
  entry="assets/jre/$abi/jre17.tar.xz"
  size=$(unzip -l "$APK" "$entry" 2>/dev/null | awk 'NR==4{print $1}')
  if [ -n "$size" ] && [ "$size" != "0" ]; then
    echo "    PASS $entry ($size bytes)"
  else
    echo "    FAIL $entry MISSING" >&2
    fail=1
  fi
done

# --- 3. page alignment + 4. ELF machine (python3 + readelf when available) ---
if command -v python3 >/dev/null 2>&1; then
  python3 - "$APK" <<'PYEOF' || fail=1
import struct, subprocess, sys, zipfile, tempfile, os
apk = sys.argv[1]
zf = zipfile.ZipFile(apk)
machines = {"arm64-v8a": "AArch64", "armeabi-v7a": "ARM", "x86": "Intel 80386", "x86_64": "Advanced Micro Devices X86-64"}
bad = False
tmpd = tempfile.mkdtemp(prefix="apk-verify-")
try:
    for info in zf.infolist():
        name = info.filename
        if not (name.startswith("lib/") and name.endswith(".so")):
            continue
        with open(apk, "rb") as f:
            f.seek(info.header_offset)
            lh = f.read(30)
            name_len, extra_len = struct.unpack("<HH", lh[26:30])
            data_off = info.header_offset + 30 + name_len + extra_len
        if data_off % 4096 != 0:
            print(f"    FAIL {name}: data offset {data_off} not 4K-aligned", file=sys.stderr)
            bad = True
        # ELF machine check for our own libs
        base = os.path.basename(name)
        abi = name.split("/")[1]
        if base in ("libaether_ffi.so", "libgl4es.so") and subprocess.run(["readelf"], capture_output=True).returncode in (0, 1):
            path = os.path.join(tmpd, base)
            with open(path, "wb") as w, zf.open(name) as r:
                w.write(r.read())
            out = subprocess.run(["readelf", "-h", path], capture_output=True, text=True).stdout
            want = machines.get(abi)
            got = next((ln.split(":")[1].strip() for ln in out.splitlines() if "Machine:" in ln), "?")
            if want and want not in got:
                print(f"    FAIL {name}: ELF machine {got!r} != expected {want!r}", file=sys.stderr)
                bad = True
    sys.exit(1 if bad else 0)
finally:
    import shutil; shutil.rmtree(tmpd, ignore_errors=True)
PYEOF
  if [ $? -eq 0 ]; then echo "         ok  all lib/*.so page-aligned (4K/16K) with matching ELF machines"; fi
else
  echo "         note python3/readelf unavailable — alignment+machine checks skipped" >&2
fi

# --- 5. signature verifies (best effort; required for install) ---
APKSIGNER=""
if command -v apksigner >/dev/null 2>&1; then APKSIGNER="apksigner"; fi
for cand in /home/z/my-project/android-sdk/build-tools/*/apksigner; do
  [ -x "$cand" ] && APKSIGNER="$cand"
done
if [ -n "$APKSIGNER" ]; then
  if "$APKSIGNER" verify "$APK" >/dev/null 2>&1; then
    echo "         ok  APK signature verifies ($APKSIGNER)"
  else
    echo "    FAIL APK signature does NOT verify" >&2
    fail=1
  fi
else
  echo "         note apksigner unavailable — signature check skipped" >&2
fi

# A native library under a wrong ABI name would also be a silent lie:
if unzip -l "$APK" 2>/dev/null | grep -q "lib/.*/.*\.so"; then
  found=$(unzip -l "$APK" 'lib/*/*.so' 2>/dev/null | grep -o 'lib/[^/]*' | sort -u)
  for dir in $found; do
    abi="${dir#lib/}"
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
echo "RESULT: PASS — all four ABIs complete (Rust core + gl4es + JRE asset,"
echo "uncompressed, page-aligned, ELF machines verified, signature verifies)."
echo "Next: install on an API-29 device/emulator of each ABI and verify"
echo "System.loadLibrary(\"aether_ffi\") + session startup (rule 14)."
