#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

if ! command -v wasm-pack >/dev/null 2>&1; then
    echo "Error: wasm-pack is not installed or not on PATH." >&2
    echo "Install it from https://rustwasm.github.io/wasm-pack/installer/ and retry." >&2
    exit 1
fi

cd "${REPO_ROOT}"
wasm-pack build --target web --out-dir web/pkg --no-opt -- --no-default-features --features wasm
