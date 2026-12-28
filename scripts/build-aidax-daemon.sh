#!/usr/bin/env bash
set -euo pipefail

# Cross-compile (or host-build) aidadx-dwarf-daemon for MOD Dwarf (Cortex-A35)
# with mandatory MOD Dwarf Buildroot ELF ABI verification (EM_AARCH64, GLIBC <= 2.27, GLIBCXX <= 3.4.28).
#
# Usage:
#   ./scripts/build-aidax-daemon.sh [--target aarch64|host] [--jack] [--sysroot <dir>] [--out <path>]
#   ./scripts/build-aidax-daemon.sh --check-abi <elf-binary>
#
# Environment variables:
#   BUILDROOT_SYSROOT       Path to MOD Dwarf Buildroot sysroot (overrides --sysroot)
#   AARCH64_LINKER          Cross-linker / CC for aarch64 (default: auto-detect aarch64-mod-linux-gnu-gcc or aarch64-linux-gnu-gcc)
#   AARCH64_CXX             Cross C++ compiler for aarch64 (default: derived from AARCH64_LINKER)
#   AARCH64_AR              Cross archiver for aarch64 (default: derived from AARCH64_LINKER)
#   MOD_DWARF_DOCKER_IMAGE  MOD Dwarf Buildroot Docker image name (default: moddwarf-new:latest)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
MANIFEST="$REPO_ROOT/daemon/Cargo.toml"

TARGET_MODE="aarch64"
WITH_JACK=0
OUT_PATH=""
SYSROOT="${BUILDROOT_SYSROOT:-}"
MOD_DWARF_DOCKER_IMAGE="${MOD_DWARF_DOCKER_IMAGE:-moddwarf-new:latest}"
CHECK_ABI_ONLY=""

MAX_GLIBC_VERSION="2.27"
MAX_GLIBCXX_VERSION="3.4.28"
MAX_CXXABI_VERSION="1.3.12"

version_le() {
    # Returns 0 if version $1 <= version $2 (numeric dot-separated comparison)
    local a="$1" b="$2"
    local IFS=.
    local -a va=($a) vb=($b)
    local len=${#va[@]}
    if (( ${#vb[@]} > len )); then
        len=${#vb[@]}
    fi
    local i ai bi
    for (( i=0; i<len; i++ )); do
        ai="${va[i]:-0}"
        bi="${vb[i]:-0}"
        if (( 10#$ai < 10#$bi )); then
            return 0
        elif (( 10#$ai > 10#$bi )); then
            return 1
        fi
    done
    return 0
}

verify_dwarf_elf_abi() {
    local bin="$1"
    if [[ ! -f "$bin" ]]; then
        echo "[ERR] ABI check failed: binary not found at '$bin'" >&2
        return 1
    fi
    if ! command -v readelf >/dev/null 2>&1; then
        echo "[ERR] ABI check requires 'readelf' (install binutils)." >&2
        return 1
    fi

    local hdr
    if ! hdr="$(readelf -h "$bin" 2>&1)"; then
        echo "[ERR] ABI check failed: '$bin' is not a valid ELF binary." >&2
        return 1
    fi

    if ! grep -qE 'Machine:[[:space:]]+AArch64' <<< "$hdr"; then
        local machine
        machine="$(grep -E 'Machine:' <<< "$hdr" | head -n1 | sed 's/^[[:space:]]*//')"
        echo "[ERR] ABI check failed for '$bin': expected Machine: AArch64, got '${machine:-unknown}'" >&2
        return 1
    fi

    local ver_out
    if ! ver_out="$(readelf -V "$bin" 2>&1)" || grep -qE '^readelf:[[:space:]]*Error:' <<< "$ver_out"; then
        echo "[ERR] ABI check failed: 'readelf -V' reported an error on '$bin' (corrupt or truncated ELF?)" >&2
        echo "$ver_out" >&2
        return 1
    fi

    local violations=0
    local tag ver

    # Reject non-numeric / ABI-incompatible GLIBC_ABI_* (e.g. GLIBC_ABI_DT_RELR) and GLIBC_PRIVATE tags
    while IFS= read -r tag; do
        [[ -z "$tag" ]] && continue
        echo "[ERR] ABI violation in '$bin': requires unsupported glibc version tag '${tag}'" >&2
        violations=1
    done < <(grep -oE 'GLIBC_(ABI_[A-Za-z0-9_]+|PRIVATE)' <<< "$ver_out" | sort -u)

    # Check GLIBC_* symbol version requirements
    while IFS= read -r ver; do
        [[ -z "$ver" ]] && continue
        if ! version_le "$ver" "$MAX_GLIBC_VERSION"; then
            echo "[ERR] ABI violation in '$bin': requires GLIBC_${ver} (MOD Dwarf Buildroot max is GLIBC_${MAX_GLIBC_VERSION})" >&2
            violations=1
        fi
    done < <(grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' <<< "$ver_out" | sed 's/^GLIBC_//' | sort -u)

    # Check GLIBCXX_* symbol version requirements (if dynamically linked to libstdc++)
    while IFS= read -r ver; do
        [[ -z "$ver" ]] && continue
        if ! version_le "$ver" "$MAX_GLIBCXX_VERSION"; then
            echo "[ERR] ABI violation in '$bin': requires GLIBCXX_${ver} (MOD Dwarf Buildroot max is GLIBCXX_${MAX_GLIBCXX_VERSION})" >&2
            violations=1
        fi
    done < <(grep -oE 'GLIBCXX_[0-9]+(\.[0-9]+)+' <<< "$ver_out" | sed 's/^GLIBCXX_//' | sort -u)

    # Check CXXABI_* symbol version requirements (if dynamically linked to libstdc++)
    while IFS= read -r ver; do
        [[ -z "$ver" ]] && continue
        if ! version_le "$ver" "$MAX_CXXABI_VERSION"; then
            echo "[ERR] ABI violation in '$bin': requires CXXABI_${ver} (MOD Dwarf Buildroot max is CXXABI_${MAX_CXXABI_VERSION})" >&2
            violations=1
        fi
    done < <(grep -oE 'CXXABI_[0-9]+(\.[0-9]+)+' <<< "$ver_out" | sed 's/^CXXABI_//' | sort -u)

    # Reject undefined getrandom@GLIBC_* imports: MOD Dwarf Buildroot libc-2.27.so
    # does not export getrandom@@GLIBC_2.25 even though the kernel supports SYS_getrandom.
    local dyn_syms
    if dyn_syms="$(readelf --dyn-syms -W "$bin" 2>/dev/null)"; then
        if grep -qE '[[:space:]]UND[[:space:]]+getrandom@GLIBC_' <<< "$dyn_syms"; then
            echo "[ERR] ABI violation in '$bin': imports 'getrandom@GLIBC_*' which is missing from MOD Dwarf's Buildroot libc-2.27.so (link with -Wl,--wrap=getrandom)" >&2
            violations=1
        fi
    fi

    if [[ "$violations" -ne 0 ]]; then
        echo "[ERR] Refusing to accept ABI-incompatible binary '$bin'." >&2
        echo "      Build inside the MOD Dwarf Buildroot Docker image ('$MOD_DWARF_DOCKER_IMAGE') or pass" >&2
        echo "      --sysroot <buildroot-sysroot> with AARCH64_LINKER=<buildroot-aarch64-gcc> (glibc <= ${MAX_GLIBC_VERSION}, libstdc++ <= GLIBCXX_${MAX_GLIBCXX_VERSION}, CXXABI <= ${MAX_CXXABI_VERSION})." >&2
        return 1
    fi

    echo "[OK] ELF ABI verified for '$bin' (AArch64, GLIBC <= ${MAX_GLIBC_VERSION}, GLIBCXX <= ${MAX_GLIBCXX_VERSION}, CXXABI <= ${MAX_CXXABI_VERSION})"
    return 0
}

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
        --sysroot)
            SYSROOT="${2:-}"
            shift 2
            ;;
        --out)
            OUT_PATH="${2:-}"
            shift 2
            ;;
        --check-abi)
            CHECK_ABI_ONLY="${2:-}"
            shift 2
            ;;
        -h|--help)
            sed -n '4,16p' "$0"
            exit 0
            ;;
        *)
            echo "[ERR] Unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ -n "$CHECK_ABI_ONLY" ]]; then
    verify_dwarf_elf_abi "$CHECK_ABI_ONLY"
    exit $?
fi

CARGO_ARGS=(build --release --manifest-path "$MANIFEST")
if [[ "$WITH_JACK" -eq 1 ]]; then
    CARGO_ARGS+=(--features jack)
fi

if [[ "$TARGET_MODE" == "aarch64" ]]; then
    RUST_TARGET="aarch64-unknown-linux-gnu"

    if [[ -n "${AARCH64_LINKER:-}" ]]; then
        CC_BIN="$AARCH64_LINKER"
    elif command -v aarch64-mod-linux-gnu-gcc >/dev/null 2>&1; then
        CC_BIN="aarch64-mod-linux-gnu-gcc"
    elif command -v aarch64-linux-gnu-gcc >/dev/null 2>&1; then
        CC_BIN="aarch64-linux-gnu-gcc"
    else
        echo "[ERR] Missing aarch64 cross-compiler (set AARCH64_LINKER or build inside Docker image '$MOD_DWARF_DOCKER_IMAGE')." >&2
        echo "      Recommended: build with the MOD Dwarf Buildroot toolchain (glibc ${MAX_GLIBC_VERSION}, libjack.so) in '$MOD_DWARF_DOCKER_IMAGE'." >&2
        exit 1
    fi

    CXX_BIN="${AARCH64_CXX:-${CC_BIN%gcc}g++}"
    AR_BIN="${AARCH64_AR:-${CC_BIN%gcc}ar}"

    if ! command -v "$CC_BIN" >/dev/null 2>&1 || ! command -v "$CXX_BIN" >/dev/null 2>&1; then
        echo "[ERR] Missing aarch64 cross-compilers ('$CC_BIN' / '$CXX_BIN')." >&2
        echo "      Build inside Docker image '$MOD_DWARF_DOCKER_IMAGE' or set AARCH64_LINKER / AARCH64_CXX / BUILDROOT_SYSROOT." >&2
        exit 1
    fi

    if ! rustup target list --installed | grep -qx "$RUST_TARGET"; then
        echo "[INFO] Installing Rust target $RUST_TARGET..."
        rustup target add "$RUST_TARGET"
    fi

    export CC_aarch64_unknown_linux_gnu="$CC_BIN"
    export CXX_aarch64_unknown_linux_gnu="$CXX_BIN"
    export AR_aarch64_unknown_linux_gnu="$AR_BIN"
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$CC_BIN"

    EXTRA_RUSTFLAGS="-C target-cpu=cortex-a35 -C target-feature=+neon -C link-arg=-Wl,--wrap=getrandom"
    # Tune C/C++ DSP backends (RTNeural/Eigen, Aether, Taj Mahal) specifically for
    # Rockchip PX30's in-order 4x Cortex-A35 pipeline + 128-bit ARM NEON FMA.
    DWARF_C_OPT="-O3 -mcpu=cortex-a35 -mtune=cortex-a35 -fno-math-errno -fno-trapping-math -ffp-contract=fast -fomit-frame-pointer"
    export CFLAGS_aarch64_unknown_linux_gnu="$DWARF_C_OPT ${CFLAGS_aarch64_unknown_linux_gnu:-}"
    export CXXFLAGS_aarch64_unknown_linux_gnu="$DWARF_C_OPT ${CXXFLAGS_aarch64_unknown_linux_gnu:-}"
    if [[ -n "$SYSROOT" ]]; then
        if [[ ! -d "$SYSROOT" ]]; then
            echo "[ERR] Specified --sysroot / BUILDROOT_SYSROOT directory does not exist: '$SYSROOT'" >&2
            exit 1
        fi
        export PKG_CONFIG_ALLOW_CROSS=1
        export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
        export PKG_CONFIG_PATH="$SYSROOT/usr/lib/pkgconfig:$SYSROOT/usr/share/pkgconfig"
        export CFLAGS_aarch64_unknown_linux_gnu="--sysroot=$SYSROOT ${CFLAGS_aarch64_unknown_linux_gnu:-}"
        export CXXFLAGS_aarch64_unknown_linux_gnu="--sysroot=$SYSROOT ${CXXFLAGS_aarch64_unknown_linux_gnu:-}"
        EXTRA_RUSTFLAGS="$EXTRA_RUSTFLAGS -C link-arg=--sysroot=$SYSROOT -L native=$SYSROOT/usr/lib"
        echo "[INFO] Using Buildroot sysroot: $SYSROOT"
    fi
    export RUSTFLAGS="${RUSTFLAGS:-} $EXTRA_RUSTFLAGS"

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

if [[ "$TARGET_MODE" == "aarch64" ]]; then
    verify_dwarf_elf_abi "$BUILT_BIN"
fi

if [[ -n "$OUT_PATH" ]]; then
    mkdir -p "$(dirname "$OUT_PATH")"
    cp -f "$BUILT_BIN" "$OUT_PATH"
    chmod 755 "$OUT_PATH"
    echo "[OK] Installed binary to $OUT_PATH"
else
    echo "[OK] Built binary at $BUILT_BIN"
fi
