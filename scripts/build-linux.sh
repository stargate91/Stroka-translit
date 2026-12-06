#!/usr/bin/env bash
set -euo pipefail

# Build the pure-Rust Stroka release binary on Linux (or inside WSL2 Ubuntu from Windows).
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
REPO_ROOT="${1:-$(cd "${SCRIPT_DIR}/.." && pwd)}"

if [[ -f "${HOME}/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "${HOME}/.cargo/env"
fi

cd "${REPO_ROOT}"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release

OUT_DIR="${REPO_ROOT}/dist-linux"
mkdir -p "${OUT_DIR}"
cp -v "${REPO_ROOT}/target/release/stroka" "${OUT_DIR}/stroka"
ls -lh "${OUT_DIR}/stroka"
