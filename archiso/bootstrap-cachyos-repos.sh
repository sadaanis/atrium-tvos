#!/usr/bin/env bash
# Idempotently enables official CachyOS signing keys and mirrorlists on a clean
# Arch Linux host or CI container before running `mkarchiso` (zero ISO forking).
set -euo pipefail

CACHYOS_KEY_ID="F3B607488DB35A47"

if [[ "$(id -u)" -ne 0 ]]; then
  echo "Error: bootstrap-cachyos-repos.sh must run as root." >&2
  exit 1
fi

pacman-key --init
if ! pacman-key --list-keys "$CACHYOS_KEY_ID" >/dev/null 2>&1; then
  pacman-key --recv-keys "$CACHYOS_KEY_ID" --keyserver keyserver.ubuntu.com
  pacman-key --lsign-key "$CACHYOS_KEY_ID"
fi

if [[ ! -f /etc/pacman.d/cachyos-mirrorlist ]]; then
  cat > /etc/pacman.d/cachyos-mirrorlist <<'EOF'
Server = https://us.cachyos.org/repo/$arch/$repo
Server = https://at.cachyos.org/repo/$arch/$repo
Server = https://download.cachyos.org/repo/$arch/$repo
EOF
fi

if [[ ! -f /etc/pacman.d/cachyos-v3-mirrorlist ]]; then
  cat > /etc/pacman.d/cachyos-v3-mirrorlist <<'EOF'
Server = https://us.cachyos.org/repo/$arch_v3/$repo
Server = https://at.cachyos.org/repo/$arch_v3/$repo
Server = https://download.cachyos.org/repo/$arch_v3/$repo
EOF
fi

# Install authoritative keyring & mirrorlist packages when CachyOS repos aren't yet synced.
if ! pacman -Q cachyos-keyring >/dev/null 2>&1; then
  pacman -U --noconfirm \
    https://mirror.cachyos.org/repo/x86_64/cachyos/cachyos-keyring-20240331-1-any.pkg.tar.zst \
    https://mirror.cachyos.org/repo/x86_64/cachyos/cachyos-mirrorlist-22-1-any.pkg.tar.zst \
    https://mirror.cachyos.org/repo/x86_64/cachyos/cachyos-v3-mirrorlist-22-1-any.pkg.tar.zst \
    || echo "Warning: continuing with fallback CachyOS mirrorlists."
fi

echo "CachyOS repositories bootstrapped cleanly."
