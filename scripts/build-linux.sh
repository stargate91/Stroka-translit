#!/usr/bin/env bash
set -euo pipefail

# Build Stroka .deb and .AppImage natively on Linux (or inside WSL2 Ubuntu from Windows).
# Uses an isolated cache under ~/.cache/stroka-linux-build so Windows node_modules and target/ are untouched.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
REPO_ROOT="${1:-$(cd "${SCRIPT_DIR}/.." && pwd)}"

CACHE_ROOT="${HOME}/.cache/stroka-linux-build"
WORK_DIR="${CACHE_ROOT}/work"
NODE_MODULES_CACHE="${CACHE_ROOT}/node_modules"

mkdir -p "${CACHE_ROOT}" "${WORK_DIR}"

if [[ -f "${HOME}/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "${HOME}/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "[stroka-linux] Rust/cargo not found. Installing via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck disable=SC1091
  source "${HOME}/.cargo/env"
fi

if ! rustup component list --installed | grep -q '^clippy'; then
  rustup component add clippy rustfmt
fi

# Preserve cached Linux node_modules across rsync
if [[ -d "${WORK_DIR}/node_modules" && ! -d "${NODE_MODULES_CACHE}" ]]; then
  mv "${WORK_DIR}/node_modules" "${NODE_MODULES_CACHE}"
fi

rsync -a --delete \
  --exclude '/node_modules' \
  --exclude '/dist' \
  --exclude '/dist-linux' \
  --exclude '/src-tauri/target' \
  --exclude '/.git' \
  "${REPO_ROOT}/" "${WORK_DIR}/"

cleanup_node_modules() {
  if [[ -d "${WORK_DIR}/node_modules" && ! -d "${NODE_MODULES_CACHE}" ]]; then
    mv "${WORK_DIR}/node_modules" "${NODE_MODULES_CACHE}"
  fi
}
trap cleanup_node_modules EXIT

LOCK_HASH="$(sha256sum "${WORK_DIR}/package-lock.json" | awk '{print $1}')"
CACHED_HASH="$(cat "${NODE_MODULES_CACHE}/.lock_hash" 2>/dev/null || echo "")"

cd "${WORK_DIR}"
if [[ -d "${NODE_MODULES_CACHE}" && "${LOCK_HASH}" == "${CACHED_HASH}" ]]; then
  echo "[stroka-linux] Reusing cached Linux node_modules."
  mv "${NODE_MODULES_CACHE}" "${WORK_DIR}/node_modules"
else
  echo "[stroka-linux] Running npm ci..."
  rm -rf "${NODE_MODULES_CACHE}"
  npm ci
  printf "%s" "${LOCK_HASH}" > "${WORK_DIR}/node_modules/.lock_hash"
fi

npm run check
# NOTE: AppImage bundling inside WSL2 sometimes needs NO_STRIP=1 if linuxdeploy strips newer distro binaries
NO_STRIP="${NO_STRIP:-1}" npm run tauri build -- --bundles deb,appimage

cleanup_node_modules

OUT_DIR="${REPO_ROOT}/dist-linux"
mkdir -p "${OUT_DIR}"
rm -f "${OUT_DIR}/"*.deb "${OUT_DIR}/"*.AppImage
cp -v "${WORK_DIR}/src-tauri/target/release/bundle/deb/"*.deb "${OUT_DIR}/"
cp -v "${WORK_DIR}/src-tauri/target/release/bundle/appimage/"*.AppImage "${OUT_DIR}/"

echo "[stroka-linux] Build complete:"
ls -lh "${OUT_DIR}/"
