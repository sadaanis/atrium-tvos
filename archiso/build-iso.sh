#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK_DIR="${SCRIPT_DIR}/work"
OUT_DIR="${SCRIPT_DIR}/out"
LOCAL_REPO=""
TEST_QEMU=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --local-repo)
      LOCAL_REPO="$2"
      shift 2
      ;;
    --test-qemu)
      TEST_QEMU=1
      shift
      ;;
    -h|--help)
      cat <<'EOF'
Usage: build-iso.sh [--local-repo /path/to/repo] [--test-qemu]
Builds the clean Arch + selective CachyOS Atrium TVOS V1 ISO via mkarchiso.
EOF
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

if [[ "$TEST_QEMU" -eq 1 ]]; then
  ISO_PATH="$(find "$OUT_DIR" -maxdepth 1 -name 'atrium-tvos-*.iso' | head -n 1 || true)"
  if [[ -z "$ISO_PATH" ]]; then
    echo "No built ISO found in $OUT_DIR" >&2
    exit 1
  fi
  DISK_IMG="${TMPDIR:-/tmp}/atrium-test-disk.qcow2"
  VARS_IMG="${TMPDIR:-/tmp}/atrium-ovmf-vars.fd"
  [[ -f "$DISK_IMG" ]] || qemu-img create -f qcow2 "$DISK_IMG" 40G
  cp -f /usr/share/edk2/x64/OVMF_VARS.4m.fd "$VARS_IMG"
  exec qemu-system-x86_64 \
    -enable-kvm -m 8192 -smp 4 \
    -drive "if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd" \
    -drive "if=pflash,format=raw,file=${VARS_IMG}" \
    -device virtio-vga-gl -display gtk,gl=on \
    -drive "file=${DISK_IMG},format=qcow2,if=virtio" \
    -cdrom "$ISO_PATH"
fi

if ! command -v mkarchiso >/dev/null 2>&1; then
  echo "mkarchiso is required. Install 'archiso' on the build host or run inside CI." >&2
  exit 1
fi

BUILD_PROFILE="${SCRIPT_DIR}"
TMP_PROFILE=""
if [[ -n "$LOCAL_REPO" ]]; then
  TMP_PROFILE="$(mktemp -d)"
  trap 'rm -rf "$TMP_PROFILE"' EXIT
  cp -a "${SCRIPT_DIR}/." "$TMP_PROFILE/"
  sed -i "s|https://tvos-repo.anid.sadaani.com/\\\$arch|file://${LOCAL_REPO}|g" "${TMP_PROFILE}/pacman.conf"
  BUILD_PROFILE="$TMP_PROFILE"
fi

mkdir -p "$WORK_DIR" "$OUT_DIR"
mkarchiso -v -w "$WORK_DIR" -o "$OUT_DIR" "$BUILD_PROFILE"
echo "Built Atrium TVOS ISO in $OUT_DIR"
