#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
REPO_DIR="${ROOT_DIR}/packaging/repo/x86_64"
GH_REPO="${ATRIUM_GH_REPO:-sadaanis/atrium-tvos}"
GH_TAG="${ATRIUM_GH_TAG:-repo-x86_64}"
R2_BUCKET="${ATRIUM_R2_BUCKET:-atrium-tvos-repo}"
MAKEPKG_USER="${ATRIUM_MAKEPKG_USER:-}"
UPLOAD_GH=0
UPLOAD_R2=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --upload-gh) UPLOAD_GH=1; shift ;;
    --upload-r2) UPLOAD_R2=1; shift ;;
    -h|--help)
      cat <<'EOF'
Usage: build-repo.sh [--upload-gh] [--upload-r2]
Builds Atrium TVOS PKGBUILDs, optionally GPG-signs packages, updates atrium-tvos.db.tar.zst.
  --upload-gh   Publish to free GitHub Releases (recommended default, $0.00 overages)
  --upload-r2   Optional Cloudflare R2 mirror strictly via r2-guard.sh failsafe
Env:
  ATRIUM_MAKEPKG_USER  Non-root user to run makepkg as when executed as root in CI
EOF
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

mkdir -p "$REPO_DIR"
for pkgdir in "${ROOT_DIR}"/packaging/pkgbuilds/*; do
  [[ -f "${pkgdir}/PKGBUILD" ]] || continue
  echo "==> Building $(basename "$pkgdir")"
  if [[ "$(id -u)" -eq 0 && -n "$MAKEPKG_USER" ]]; then
    chown -R "${MAKEPKG_USER}:${MAKEPKG_USER}" "$REPO_DIR" "$pkgdir" "${ROOT_DIR}/atrium-os" "${ROOT_DIR}/hydra-main" 2>/dev/null || true
    su - "$MAKEPKG_USER" -c "cd '${pkgdir}' && PKGDEST='${REPO_DIR}' makepkg -f -d --skipinteg"
  else
    (cd "$pkgdir" && PKGDEST="$REPO_DIR" makepkg -f -d --skipinteg)
  fi
done

if [[ -n "${ATRIUM_GPG_KEY:-}" ]]; then
  for pkg in "${REPO_DIR}"/*.pkg.tar.zst; do
    gpg --batch --yes --detach-sign --local-user "$ATRIUM_GPG_KEY" "$pkg"
  done
  repo-add --sign --key "$ATRIUM_GPG_KEY" "${REPO_DIR}/atrium-tvos.db.tar.zst" "${REPO_DIR}"/*.pkg.tar.zst
else
  repo-add "${REPO_DIR}/atrium-tvos.db.tar.zst" "${REPO_DIR}"/*.pkg.tar.zst
fi

if [[ "$UPLOAD_GH" -eq 1 ]]; then
  if ! command -v gh >/dev/null 2>&1; then
    echo "GitHub CLI (gh) is required for --upload-gh." >&2
    exit 1
  fi
  if ! gh release view "$GH_TAG" --repo "$GH_REPO" >/dev/null 2>&1; then
    gh release create "$GH_TAG" --repo "$GH_REPO" --title "Atrium TVOS Pacman Repo (${GH_TAG})" \
      --notes "Automated signed Pacman repository hosted on GitHub Releases (zero overages)." --latest=false
  fi
  gh release upload "$GH_TAG" --repo "$GH_REPO" --clobber "${REPO_DIR}"/*
fi

if [[ "$UPLOAD_R2" -eq 1 ]]; then
  "${SCRIPT_DIR}/r2-guard.sh" --bucket "$R2_BUCKET" --dir "$REPO_DIR" --prefix "x86_64"
fi

echo "Atrium TVOS repository staged at ${REPO_DIR}"
