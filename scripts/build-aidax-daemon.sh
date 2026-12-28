#!/usr/bin/env bash
set -euo pipefail

# Cross-compile (or host-build) aidadx-dwarf-daemon for MOD Dwarf (Cortex-A35).
#
# Usage:
#   ./scripts/build-aidax-daemon.sh [--target aarch64|host] [--jack] [--out <path>]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
MANIFEST="$REPO_ROOT/daemon/Cargo.toml"

TARGET_MODE="aarch64"
WITH_JACK=0
OUT_PATH=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --target)
            TARGET_MODE="${2:-}"
            shift 2
            ;;
        --jack)
            WITH_JACK=1
            shift
            ;;
        --out)
            OUT_PATH="${2:-}"
            shift 2
            ;;
        -h|--help)
            sed -n '3,7p' "$0"
            exit 0
            ;;
        *)
            echo "[ERR] Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

CARGO_ARGS=(build --release --manifest-path "$MANIFEST")
if [[ "$WITH_JACK" -eq 1 ]]; then
    CARGO_ARGS+=(--features jack)
fi

if [[ "$TARGET_MODE" == "aarch64" ]]; then
    RUST_TARGET="aarch64-unknown-linux-gnu"
    if ! command -v aarch64-linux-gnu-gcc >/dev/null 2>&1 || ! command -v aarch64-linux-gnu-g++ >/dev/null 2>&1; then
        echo "[ERR] Missing aarch64 cross-compilers (aarch64-linux-gnu-gcc / aarch64-linux-gnu-g++)." >&2
        echo "      Install on Debian/Ubuntu: sudo apt-get install gcc-aarch64-linux-gnu g++-aarch64-linux-gnu" >&2
        exit 1
    fi
    if ! rustup target list --installed | grep -qx "$RUST_TARGET"; then
        echo "[INFO] Installing Rust target $RUST_TARGET..."
        rustup target add "$RUST_TARGET"
    fi

    export CC_aarch64_unknown_linux_gnu="aarch64-linux-gnu-gcc"
    export CXX_aarch64_unknown_linux_gnu="aarch64-linux-gnu-g++"
    export AR_aarch64_unknown_linux_gnu="aarch64-linux-gnu-ar"
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="aarch64-linux-gnu-gcc"
    export RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=cortex-a35"

    CARGO_ARGS+=(--target "$RUST_TARGET")
    BUILT_BIN="$REPO_ROOT/daemon/target/$RUST_TARGET/release/aidadx-dwarf-daemon"
elif [[ "$TARGET_MODE" == "host" ]]; then
    BUILT_BIN="$REPO_ROOT/daemon/target/release/aidadx-dwarf-daemon"
else
    echo "[ERR] Unsupported --target '$TARGET_MODE' (expected: aarch64 or host)" >&2
    exit 2
fi

echo "[INFO] Building aidadx-dwarf-daemon (target=$TARGET_MODE, jack=$WITH_JACK)"
cargo "${CARGO_ARGS[@]}"

if [[ -n "$OUT_PATH" ]]; then
    mkdir -p "$(dirname "$OUT_PATH")"
    cp -f "$BUILT_BIN" "$OUT_PATH"
    chmod 755 "$OUT_PATH"
    echo "[OK] Installed binary to $OUT_PATH"
else
    echo "[OK] Built binary at $BUILT_BIN"
fi
