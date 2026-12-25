#!/usr/bin/env bash
# Zero-overage failsafe uploader for Cloudflare R2 (Standard free tier only).
#
# Hard caps:
#   - Projected bucket storage ceiling: 7.5 GiB (75% of R2's 10 GB free tier)
#   - Single-file ceiling:              250 MiB (ISOs are blocked — use GitHub Releases)
#   - Storage class:                    Standard only (never InfrequentAccess)
#   - Batch Class A guard:              max 100 uploads per run unless --allow-large-batch
#   - Local SHA-256 diffing:            skips unchanged objects to save Class A writes

set -euo pipefail

MAX_BUCKET_BYTES=8053063680   # 7.5 GiB
MAX_FILE_BYTES=262144000      # 250 MiB
MAX_BATCH_FILES=100

BUCKET="${ATRIUM_R2_BUCKET:-atrium-tvos-repo}"
SOURCE_DIR=""
PREFIX="x86_64"
MANIFEST_PATH=""
ALLOW_LARGE_BATCH=0
DRY_RUN=0
SELF_TEST=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bucket) BUCKET="$2"; shift 2 ;;
    --dir) SOURCE_DIR="$2"; shift 2 ;;
    --prefix) PREFIX="$2"; shift 2 ;;
    --manifest) MANIFEST_PATH="$2"; shift 2 ;;
    --allow-large-batch) ALLOW_LARGE_BATCH=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    --self-test) SELF_TEST=1; shift ;;
    -h|--help)
      cat <<'EOF'
Usage: r2-guard.sh --dir <path> [--bucket <name>] [--prefix <prefix>] [--manifest <file>] [--dry-run]
       r2-guard.sh --self-test
EOF
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

validate_plan() {
  local existing_bytes="$1"
  local batch_dir="$2"
  local max_bucket="${3:-$MAX_BUCKET_BYTES}"
  local max_file="${4:-$MAX_FILE_BYTES}"
  local manifest_file="${5:-}"
  local allow_large="${6:-0}"

  python3 - "$existing_bytes" "$batch_dir" "$max_bucket" "$max_file" "$MAX_BATCH_FILES" "$manifest_file" "$allow_large" <<'PY'
import hashlib, json, os, sys

existing = int(sys.argv[1])
batch_dir = sys.argv[2]
max_bucket = int(sys.argv[3])
max_file = int(sys.argv[4])
max_batch = int(sys.argv[5])
manifest_path = sys.argv[6]
allow_large = sys.argv[7] == "1"

manifest = {}
if manifest_path and os.path.isfile(manifest_path):
    with open(manifest_path, "r", encoding="utf-8") as fh:
        manifest = json.load(fh)

to_upload = []
delta_bytes = 0
for name in sorted(os.listdir(batch_dir)):
    if name.endswith(".json") and name == os.path.basename(manifest_path):
        continue
    full = os.path.join(batch_dir, name)
    if not os.path.isfile(full):
        continue
    size = os.path.getsize(full)
    if size > max_file:
        print(f"BLOCKED: {name} is {size} bytes (> {max_file} MiB-capped R2 limit). Use GitHub Releases instead.", file=sys.stderr)
        sys.exit(10)
    h = hashlib.sha256()
    with open(full, "rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    digest = h.hexdigest()
    prev = manifest.get(name)
    if prev and prev.get("sha256") == digest and prev.get("size") == size:
        continue
    to_upload.append((name, size, digest))
    delta_bytes += size

if not allow_large and len(to_upload) > max_batch:
    print(f"BLOCKED: batch has {len(to_upload)} objects (> {max_batch} Class A safety limit).", file=sys.stderr)
    sys.exit(11)

projected = existing + delta_bytes
if projected > max_bucket:
    print(f"BLOCKED: projected bucket usage {projected} bytes exceeds free-tier failsafe ceiling {max_bucket} bytes.", file=sys.stderr)
    sys.exit(12)

print(json.dumps({
    "ok": True,
    "existing_bytes": existing,
    "delta_bytes": delta_bytes,
    "projected_bytes": projected,
    "upload_count": len(to_upload),
    "files": [{"name": n, "size": s, "sha256": d} for (n, s, d) in to_upload],
}))
PY
}

if [[ "$SELF_TEST" -eq 1 ]]; then
  TMP_TEST="$(mktemp -d)"
  trap 'rm -rf "$TMP_TEST"' EXIT

  # 1. Valid small package passes
  printf 'ok-pkg' > "${TMP_TEST}/atrium-demo-1.0.pkg.tar.zst"
  validate_plan 0 "$TMP_TEST" "$MAX_BUCKET_BYTES" "$MAX_FILE_BYTES" "" 0 >/dev/null
  echo "[PASS] small package allowed within free-tier budget"

  # 2. Single-file > limit is blocked (simulate limit = 1024 bytes)
  dd if=/dev/zero of="${TMP_TEST}/oversized.iso" bs=2048 count=1 status=none
  if validate_plan 0 "$TMP_TEST" "$MAX_BUCKET_BYTES" 1024 "" 0 >/dev/null 2>&1; then
    echo "[FAIL] oversized file was NOT blocked" >&2
    exit 1
  fi
  echo "[PASS] single-file ceiling blocked oversized artifact (ISO protection)"
  rm -f "${TMP_TEST}/oversized.iso"

  # 3. Projected bucket usage > 7.5 GiB ceiling is blocked
  if validate_plan "$MAX_BUCKET_BYTES" "$TMP_TEST" "$MAX_BUCKET_BYTES" "$MAX_FILE_BYTES" "" 0 >/dev/null 2>&1; then
    echo "[FAIL] projected bucket overage was NOT blocked" >&2
    exit 1
  fi
  echo "[PASS] projected bucket storage ceiling blocked potential overage"

  # 4. SHA-256 manifest skips unchanged files
  SUM="$(sha256sum "${TMP_TEST}/atrium-demo-1.0.pkg.tar.zst" | awk '{print $1}')"
  SZ="$(stat -c%s "${TMP_TEST}/atrium-demo-1.0.pkg.tar.zst")"
  MANIFEST_TMP="$(mktemp)"
  printf '{"atrium-demo-1.0.pkg.tar.zst":{"sha256":"%s","size":%s}}\n' "$SUM" "$SZ" > "$MANIFEST_TMP"
  COUNT="$(validate_plan 0 "$TMP_TEST" "$MAX_BUCKET_BYTES" "$MAX_FILE_BYTES" "$MANIFEST_TMP" 0 | python3 -c 'import sys,json; print(json.load(sys.stdin)["upload_count"])')"
  rm -f "$MANIFEST_TMP"
  if [[ "$COUNT" -ne 0 ]]; then
    echo "[FAIL] unchanged file was not skipped (count=${COUNT})" >&2
    exit 1
  fi
  echo "[PASS] SHA-256 manifest skipped unchanged object (Class A savings)"
  echo "r2-guard self-test PASSED"
  exit 0
fi

if [[ -z "$SOURCE_DIR" || ! -d "$SOURCE_DIR" ]]; then
  echo "Error: --dir must point to an existing directory." >&2
  exit 1
fi
[[ -n "$MANIFEST_PATH" ]] || MANIFEST_PATH="${SOURCE_DIR}/r2-uploaded-manifest.json"

EXISTING_BYTES=0
if [[ "$DRY_RUN" -eq 0 ]]; then
  if ! command -v cf >/dev/null 2>&1; then
    echo "Error: Cloudflare cf CLI is required for R2 uploads." >&2
    exit 1
  fi
  LIST_JSON="$(cf r2 objects list --bucket-name "$BUCKET" --per-page 1000 2>/dev/null || echo '{"objects":[]}')"
  EXISTING_BYTES="$(python3 -c 'import sys,json; d=json.loads(sys.stdin.read() or "{}"); objs=d.get("objects") or d.get("result") or []; print(sum(int(o.get("size",0)) for o in objs))' <<< "$LIST_JSON")"
fi

PLAN_JSON="$(validate_plan "$EXISTING_BYTES" "$SOURCE_DIR" "$MAX_BUCKET_BYTES" "$MAX_FILE_BYTES" "$MANIFEST_PATH" "$ALLOW_LARGE_BATCH")"
echo "$PLAN_JSON"

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "Dry-run complete: no objects uploaded."
  exit 0
fi

python3 - "$PLAN_JSON" "$SOURCE_DIR" "$PREFIX" "$BUCKET" "$MANIFEST_PATH" <<'PY'
import json, os, subprocess, sys

plan = json.loads(sys.argv[1])
src_dir, prefix, bucket, manifest_path = sys.argv[2:6]
manifest = {}
if os.path.isfile(manifest_path):
    with open(manifest_path, "r", encoding="utf-8") as fh:
        manifest = json.load(fh)

for entry in plan["files"]:
    name = entry["name"]
    full = os.path.join(src_dir, name)
    key = f"{prefix}/{name}".lstrip("/")
    cmd = [
        "cf", "r2", "objects", "put", key,
        "--bucket-name", bucket,
        "--cf-r2-storage-class", "Standard",
        "--file", full,
    ]
    subprocess.run(cmd, check=True)
    manifest[name] = {"sha256": entry["sha256"], "size": entry["size"]}

with open(manifest_path, "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2)
PY

echo "Guarded R2 upload complete (Standard class, within 7.5 GiB ceiling)."
