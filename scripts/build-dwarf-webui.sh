#!/usr/bin/env bash
set -euo pipefail

# Build the real Rust WebAssembly AIDA-X UI (crates/aidadx_web) from upstream AIDA-X
# and stage it with the MOD Dwarf API/SSE host shell (daemon/wasm-shell).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -z "${AIDAX_UPSTREAM_DIR:-}" ]]; then
    if [[ -f "$REPO_ROOT/../../aida-x-spunktsch/crates/aidadx_web/Cargo.toml" ]]; then
        AIDAX_UPSTREAM_DIR="$REPO_ROOT/../../aida-x-spunktsch"
    elif [[ -f "$REPO_ROOT/../aida-x-spunktsch/crates/aidadx_web/Cargo.toml" ]]; then
        AIDAX_UPSTREAM_DIR="$REPO_ROOT/../aida-x-spunktsch"
    else
        AIDAX_UPSTREAM_DIR="$REPO_ROOT/../AIDA-X"
    fi
fi

OUT_DIR="${1:-$REPO_ROOT/daemon/target/web-dwarf}"

echo "[INFO] Building aidadx_web WASM from $AIDAX_UPSTREAM_DIR -> $OUT_DIR"
(
    cd "$AIDAX_UPSTREAM_DIR"
    RUSTFLAGS="-C target-feature=+simd128" cargo build -p aidadx_web \
        --target wasm32-unknown-unknown --release
)

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/pkg"
wasm-bindgen --target web --no-typescript --out-dir "$OUT_DIR/pkg" \
    "$AIDAX_UPSTREAM_DIR/target/wasm32-unknown-unknown/release/aidadx_web.wasm"

cp "$REPO_ROOT/daemon/wasm-shell/index.html" "$REPO_ROOT/daemon/wasm-shell/dwarf-app.js" "$OUT_DIR/"
echo "[OK] Staged Rust WASM Dwarf Web UI in $OUT_DIR"
ls -lh "$OUT_DIR" "$OUT_DIR/pkg"
