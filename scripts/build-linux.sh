#!/usr/bin/env bash
set -euo pipefail

# Build pure-Rust Stroka release binary, .deb package, and Type-2 .AppImage on Linux / WSL2.
# Uses an isolated cache under ~/.cache/stroka-linux-build so Windows target/ stays untouched.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
REPO_ROOT="${1:-$(cd "${SCRIPT_DIR}/.." && pwd)}"

CACHE_ROOT="${HOME}/.cache/stroka-linux-build"
WORK_DIR="${CACHE_ROOT}/work"
LINUX_TARGET_DIR="${CACHE_ROOT}/target"

mkdir -p "${CACHE_ROOT}" "${WORK_DIR}" "${LINUX_TARGET_DIR}"

if [[ -f "${HOME}/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "${HOME}/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "[stroka-linux] ERROR: cargo not found on PATH. Install stable Rust via your package manager or https://rustup.rs before running this script." >&2
  exit 1
fi

rsync -a --delete \
  --exclude '/target' \
  --exclude '/dist-linux' \
  --exclude '/dist-windows' \
  --exclude '/.git' \
  "${REPO_ROOT}/" "${WORK_DIR}/"

cd "${WORK_DIR}"
export CARGO_TARGET_DIR="${LINUX_TARGET_DIR}"

VERSION="$(sed -nE 's/^version\s*=\s*"([^"]+)".*/\1/p' Cargo.toml | head -n 1 | tr -d '\r')"
if [[ -z "${VERSION}" ]]; then
  echo "[stroka-linux] Failed to parse version from Cargo.toml" >&2
  exit 1
fi

echo "[stroka-linux] Verifying format, clippy, and unit tests for v${VERSION}..."
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]] && command -v xvfb-run >/dev/null 2>&1; then
  xvfb-run -a cargo test
else
  cargo test
fi

echo "[stroka-linux] Building release binary..."
cargo build --release

BIN_PATH="${LINUX_TARGET_DIR}/release/stroka"
OUT_DIR="${REPO_ROOT}/dist-linux"
mkdir -p "${OUT_DIR}"
rm -f "${OUT_DIR}/stroka" "${OUT_DIR}/"*.deb "${OUT_DIR}/"*.AppImage "${OUT_DIR}/SHA256SUMS.txt"
cp -f "${BIN_PATH}" "${OUT_DIR}/stroka"
chmod 0755 "${OUT_DIR}/stroka"

# --- .deb package ---
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_STAGE="${WORK_DIR}/deb-pkg"
  rm -rf "${DEB_STAGE}"
  mkdir -p \
    "${DEB_STAGE}/DEBIAN" \
    "${DEB_STAGE}/usr/bin" \
    "${DEB_STAGE}/usr/share/applications" \
    "${DEB_STAGE}/usr/share/icons/hicolor/32x32/apps" \
    "${DEB_STAGE}/usr/share/icons/hicolor/128x128/apps" \
    "${DEB_STAGE}/usr/share/icons/hicolor/scalable/apps"

  install -m 0755 "${BIN_PATH}" "${DEB_STAGE}/usr/bin/stroka"
  install -m 0644 "${WORK_DIR}/assets/32x32.png" "${DEB_STAGE}/usr/share/icons/hicolor/32x32/apps/stroka.png"
  install -m 0644 "${WORK_DIR}/assets/128x128.png" "${DEB_STAGE}/usr/share/icons/hicolor/128x128/apps/stroka.png"
  install -m 0644 "${WORK_DIR}/assets/stroka-logo.svg" "${DEB_STAGE}/usr/share/icons/hicolor/scalable/apps/stroka.svg"

  cat > "${DEB_STAGE}/usr/share/applications/stroka.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Version=1.0
Name=Stroka
Comment=Pure-Rust Russian phonetic transliteration pad
Exec=/usr/bin/stroka
Icon=stroka
Terminal=false
Categories=Utility;
StartupWMClass=stroka
DESKTOP
  chmod 0644 "${DEB_STAGE}/usr/share/applications/stroka.desktop"

  DEB_DEPENDS="libc6, libdbus-1-3, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libwayland-client0, libfontconfig1"
  if command -v dpkg-shlibdeps >/dev/null 2>&1; then
    SHLIB_STAGE="${WORK_DIR}/shlib-stage"
    rm -rf "${SHLIB_STAGE}"
    mkdir -p "${SHLIB_STAGE}/debian"
    cat > "${SHLIB_STAGE}/debian/control" <<'SHLIB_CTRL'
Source: stroka

Package: stroka
Architecture: amd64
SHLIB_CTRL
    DETECTED_DEPENDS="$(cd "${SHLIB_STAGE}" && dpkg-shlibdeps -O "${BIN_PATH}" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
    if [[ -n "${DETECTED_DEPENDS}" ]]; then
      DEB_DEPENDS="${DETECTED_DEPENDS}, libdbus-1-3, libxkbcommon0, libx11-6, libwayland-client0, libfontconfig1"
    fi
    rm -rf "${SHLIB_STAGE}"
  fi

  cat > "${DEB_STAGE}/DEBIAN/control" <<CONTROL
Package: stroka
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Levi <stargate91@users.noreply.github.com>
Depends: ${DEB_DEPENDS}
Description: Pure-Rust desktop Russian phonetic transliteration pad
 Type Russian phonetically on any Latin keyboard using translit.ru rules
 without changing your OS input layout.
CONTROL

  DEB_OUT="${OUT_DIR}/Stroka_${VERSION}_amd64.deb"
  dpkg-deb --build --root-owner-group "${DEB_STAGE}" "${DEB_OUT}"
  echo "[stroka-linux] Built .deb: ${DEB_OUT}"
else
  echo "[stroka-linux] WARNING: dpkg-deb not installed; skipping .deb build"
fi

# --- Type-2 AppImage ---
APPIMAGE_RUNTIME=""
for candidate in \
  "${APPIMAGE_RUNTIME_PATH:-}" \
  "${HOME}/.cache/stroka-linux-build/runtime-x86_64" \
  /usr/lib/appimagekit/runtime \
  /usr/local/lib/appimagekit/runtime; do
  if [[ -n "${candidate}" && ( -x "${candidate}" || -f "${candidate}" ) ]]; then
    APPIMAGE_RUNTIME="${candidate}"
    break
  fi
done

if [[ -n "${APPIMAGE_RUNTIME}" && -n "${APPIMAGE_RUNTIME_SHA256:-}" ]]; then
  echo "${APPIMAGE_RUNTIME_SHA256}  ${APPIMAGE_RUNTIME}" | sha256sum -c -
fi

if [[ -n "${APPIMAGE_RUNTIME}" ]] && command -v mksquashfs >/dev/null 2>&1; then
  APPDIR="${WORK_DIR}/Stroka.AppDir"
  rm -rf "${APPDIR}"
  mkdir -p \
    "${APPDIR}/usr/bin" \
    "${APPDIR}/usr/share/icons/hicolor/128x128/apps" \
    "${APPDIR}/usr/share/icons/hicolor/scalable/apps"

  install -m 0755 "${BIN_PATH}" "${APPDIR}/usr/bin/stroka"
  install -m 0644 "${WORK_DIR}/assets/128x128.png" "${APPDIR}/stroka.png"
  install -m 0644 "${WORK_DIR}/assets/128x128.png" "${APPDIR}/.DirIcon"
  install -m 0644 "${WORK_DIR}/assets/128x128.png" "${APPDIR}/usr/share/icons/hicolor/128x128/apps/stroka.png"
  install -m 0644 "${WORK_DIR}/assets/stroka-logo.svg" "${APPDIR}/usr/share/icons/hicolor/scalable/apps/stroka.svg"

  cat > "${APPDIR}/stroka.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Version=1.0
Name=Stroka
Comment=Pure-Rust Russian phonetic transliteration pad
Exec=stroka
Icon=stroka
Terminal=false
Categories=Utility;
StartupWMClass=stroka
DESKTOP
  chmod 0644 "${APPDIR}/stroka.desktop"

  cat > "${APPDIR}/AppRun" <<'APPRUN'
#!/usr/bin/env sh
HERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
exec "${HERE}/usr/bin/stroka" "$@"
APPRUN
  chmod 0755 "${APPDIR}/AppRun"

  SQUASH_OUT="${WORK_DIR}/stroka.squashfs"
  rm -f "${SQUASH_OUT}"
  mksquashfs "${APPDIR}" "${SQUASH_OUT}" -root-owned -noappend -comp gzip >/dev/null

  APPIMAGE_OUT="${OUT_DIR}/Stroka_${VERSION}_amd64.AppImage"
  cat "${APPIMAGE_RUNTIME}" "${SQUASH_OUT}" > "${APPIMAGE_OUT}"
  chmod 0755 "${APPIMAGE_OUT}"
  echo "[stroka-linux] Built AppImage: ${APPIMAGE_OUT}"
else
  echo "[stroka-linux] WARNING: mksquashfs or AppImage runtime not available; skipping .AppImage build"
fi

(cd "${OUT_DIR}" && sha256sum * > SHA256SUMS.txt)
echo "[stroka-linux] Build complete:"
ls -lh "${OUT_DIR}/"
