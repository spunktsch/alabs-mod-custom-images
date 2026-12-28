#!/usr/bin/env bash
set -euo pipefail

# Brick-proof post-pack & standalone verifier for MOD Dwarf custom firmware images (.tar).
#
# Usage:
#   ./scripts/verify-dwarf-image.sh --base <base-moddwarf.tar> --image <output.tar> [--aidax] [--skip-abi]
#
# Verifies:
#   1. Outer .tar integrity and optional .tar.sha1 checksum.
#   2. Inner SHA1SUMS passes sha1sum -c for mod-dwarf-controller.bin, restore.tar.xz, system.tar.xz, VERSIONS.
#   3. VERSIONS contains platform=moddwarf and matching restore= revision from base .tar.
#   4. restore.tar.xz is byte-for-byte identical (SHA1 & SHA256) to base .tar.
#   5. system.tar.xz has ZERO non-root/root entries and preserves exact mode/setuid on /sbin/reboot & /bin/busybox.
#   6. If --aidax: verifies daemon, wrapper, webui, release file, systemd unit & symlinks, and ELF ABI (unless --skip-abi).
#   7. If not --aidax: verifies aidadx-dwarf.service is NOT leaked into Starless images.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

BASE_TAR=""
IMAGE_TAR=""
IS_AIDAX=0
SKIP_ABI=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --base)
            BASE_TAR="${2:-}"
            shift 2
            ;;
        --image)
            IMAGE_TAR="${2:-}"
            shift 2
            ;;
        --aidax)
            IS_AIDAX=1
            shift
            ;;
        --skip-abi)
            SKIP_ABI=1
            shift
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

if [[ -z "$BASE_TAR" || -z "$IMAGE_TAR" ]]; then
    echo "[ERR] Both --base <base.tar> and --image <output.tar> are required." >&2
    exit 2
fi
if [[ ! -f "$BASE_TAR" ]]; then
    echo "[ERR] Base image tar not found: $BASE_TAR" >&2
    exit 1
fi
if [[ ! -f "$IMAGE_TAR" ]]; then
    echo "[ERR] Output image tar not found: $IMAGE_TAR" >&2
    exit 1
fi

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/verify-dwarf-image.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

mkdir -p "$WORK_DIR/base" "$WORK_DIR/out"

fail() {
    echo "[FAIL] $*" >&2
    exit 1
}

pass() {
    echo "[PASS] $*"
}

# 1. Outer tar integrity & optional .tar.sha1
if ! tar -tf "$IMAGE_TAR" >/dev/null 2>&1; then
    fail "Output archive is not a valid tar: $IMAGE_TAR"
fi
if [[ -f "${IMAGE_TAR}.sha1" ]]; then
    (
        cd "$(dirname "$IMAGE_TAR")"
        sha1sum -c --quiet "$(basename "${IMAGE_TAR}.sha1")"
    ) || fail "Outer .tar.sha1 checksum mismatch for $IMAGE_TAR"
    pass "Outer .tar and .tar.sha1 verified"
else
    pass "Outer .tar integrity verified (no .tar.sha1 sidecar)"
fi

# Extract outer tars
tar -xf "$BASE_TAR" -C "$WORK_DIR/base" || fail "Failed to extract base tar: $BASE_TAR"
tar -xf "$IMAGE_TAR" -C "$WORK_DIR/out" || fail "Failed to extract output tar: $IMAGE_TAR"

# 2. Inner SHA1SUMS, allowed outer entries, & MCU binary size
[[ -f "$WORK_DIR/out/SHA1SUMS" ]] || fail "Missing inner SHA1SUMS in $IMAGE_TAR"
while IFS= read -r entry; do
    [[ -z "$entry" ]] && continue
    case "$entry" in
        SHA1SUMS|VERSIONS|mod-dwarf-controller.bin|restore.tar.xz|system.tar.xz)
            ;;
        *)
            fail "Unexpected entry in outer tar '$IMAGE_TAR': $entry"
            ;;
    esac
done < <(find "$WORK_DIR/out" -mindepth 1 -maxdepth 1 -printf '%f\n' | sort)

for required in mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS; do
    [[ -f "$WORK_DIR/out/$required" ]] || fail "Missing required entry '$required' in $IMAGE_TAR"
    grep -qE "[[:space:]](\./)?${required}$" "$WORK_DIR/out/SHA1SUMS" \
        || fail "SHA1SUMS does not list required entry '$required'"
done
MCU_BIN_SIZE="$(stat -c%s "$WORK_DIR/out/mod-dwarf-controller.bin")"
[[ "$MCU_BIN_SIZE" -ge 4096 ]] \
    || fail "Outer mod-dwarf-controller.bin is too small (${MCU_BIN_SIZE} bytes; expected >= 4096 bytes)"
(
    cd "$WORK_DIR/out"
    sha1sum -c --quiet SHA1SUMS
) || fail "Inner SHA1SUMS verification failed!"
pass "Inner SHA1SUMS, outer tar whitelist, and mod-dwarf-controller.bin (${MCU_BIN_SIZE} bytes) verified"

# 3. VERSIONS check
[[ -f "$WORK_DIR/base/VERSIONS" ]] || fail "Base tar missing VERSIONS"
grep -qx 'platform=moddwarf' "$WORK_DIR/out/VERSIONS" \
    || fail "VERSIONS missing 'platform=moddwarf'"
BASE_RESTORE_REV="$(grep -E '^restore=' "$WORK_DIR/base/VERSIONS" | head -n1 | cut -d= -f2-)"
OUT_RESTORE_REV="$(grep -E '^restore=' "$WORK_DIR/out/VERSIONS" | head -n1 | cut -d= -f2-)"
[[ -n "$BASE_RESTORE_REV" ]] || fail "Base VERSIONS has empty restore= revision"
[[ "$OUT_RESTORE_REV" == "$BASE_RESTORE_REV" ]] \
    || fail "VERSIONS restore= mismatch (base='$BASE_RESTORE_REV', out='$OUT_RESTORE_REV')"
pass "VERSIONS platform=moddwarf and restore=${OUT_RESTORE_REV} match base image"

# 4. Byte-for-byte identical restore.tar.xz
[[ -f "$WORK_DIR/base/restore.tar.xz" ]] || fail "Base tar missing restore.tar.xz"
BASE_RESTORE_SHA1="$(sha1sum "$WORK_DIR/base/restore.tar.xz" | awk '{print $1}')"
OUT_RESTORE_SHA1="$(sha1sum "$WORK_DIR/out/restore.tar.xz" | awk '{print $1}')"
BASE_RESTORE_SHA256="$(sha256sum "$WORK_DIR/base/restore.tar.xz" | awk '{print $1}')"
OUT_RESTORE_SHA256="$(sha256sum "$WORK_DIR/out/restore.tar.xz" | awk '{print $1}')"
[[ "$BASE_RESTORE_SHA1" == "$OUT_RESTORE_SHA1" && "$BASE_RESTORE_SHA256" == "$OUT_RESTORE_SHA256" ]] \
    || fail "restore.tar.xz was modified! (base sha256=$BASE_RESTORE_SHA256, out sha256=$OUT_RESTORE_SHA256)"
pass "restore.tar.xz is byte-for-byte identical to base image (sha256=${OUT_RESTORE_SHA256:0:16}...)"

# 5. Inspect system.tar.xz ownership, MCU binary & setuid preservation
BASE_LIST="$WORK_DIR/base_system.list"
OUT_LIST="$WORK_DIR/out_system.list"
tar -tvJf "$WORK_DIR/base/system.tar.xz" > "$BASE_LIST" || fail "Failed to list base system.tar.xz"
tar -tvJf "$WORK_DIR/out/system.tar.xz" > "$OUT_LIST" || fail "Failed to list output system.tar.xz"

# Base-relative non-root/root ownership check:
# Any non-root/root (0/0) entry in output system.tar.xz MUST already exist in base system.tar.xz
# with the exact same normalized path and owner/group.
NEW_NON_ROOT="$(awk '
    function norm(p) { sub(/^\.\//, "", p); sub(/^\//, "", p); return p }
    NR == FNR {
        base_owner[norm($6)] = $2
        next
    }
    {
        owner = $2
        if (owner != "root/root" && owner != "0/0") {
            p = norm($6)
            if (!(p in base_owner) || base_owner[p] != owner) {
                print
            }
        }
    }
' "$BASE_LIST" "$OUT_LIST")"
if [[ -n "$NEW_NON_ROOT" ]]; then
    echo "$NEW_NON_ROOT" | head -n 20 >&2
    fail "Found newly-introduced non-root/root owned entries in system.tar.xz!"
fi
pass "Zero newly-introduced non-root/root entries in system.tar.xz (base-relative check)"

# Helper to find entry line in tar -tvJf output by normalized path (with or without leading ./)
lookup_tar_entry() {
    local list_file="$1"
    local rel_path="$2" # without leading ./ or /
    awk -v p="$rel_path" '
        {
            # Field 6 is path (for symlinks, field 6 is path, field 7 is "->", field 8 is target)
            path = $6
            sub(/^\.\//, "", path)
            sub(/^\//, "", path)
            if (path == p) { print; exit }
        }
    ' "$list_file"
}

# Verify inner MCU controller binary exists, is >= 4096 bytes, and /usr/share/mod/controller/* is root/root
mcu_inner_line="$(lookup_tar_entry "$OUT_LIST" "usr/share/mod/controller/mod-dwarf-controller.bin")"
[[ -n "$mcu_inner_line" ]] || fail "Missing /usr/share/mod/controller/mod-dwarf-controller.bin in system.tar.xz"
mcu_inner_size="$(awk '{print $3}' <<< "$mcu_inner_line")"
[[ "$mcu_inner_size" =~ ^[0-9]+$ && "$mcu_inner_size" -ge 4096 ]] \
    || fail "Inner /usr/share/mod/controller/mod-dwarf-controller.bin is too small (${mcu_inner_size} bytes; expected >= 4096 bytes)"
BAD_CTRL_OWNER="$(awk '
    function norm(p) { sub(/^\.\//, "", p); sub(/^\//, "", p); return p }
    {
        p = norm($6)
        if (p ~ /^usr\/share\/mod\/controller(\/|$)/ && $2 != "root/root" && $2 != "0/0") {
            print
        }
    }
' "$OUT_LIST")"
if [[ -n "$BAD_CTRL_OWNER" ]]; then
    echo "$BAD_CTRL_OWNER" | head -n 20 >&2
    fail "Non-root/root ownership found under /usr/share/mod/controller!"
fi
pass "Inner /usr/share/mod/controller/mod-dwarf-controller.bin verified (${mcu_inner_size} bytes, root/root)"

# Check critical system binaries preserve exact mode/setuid and root/root from base
for crit in sbin/reboot bin/busybox usr/sbin/reboot usr/bin/busybox; do
    base_line="$(lookup_tar_entry "$BASE_LIST" "$crit")"
    if [[ -n "$base_line" ]]; then
        out_line="$(lookup_tar_entry "$OUT_LIST" "$crit")"
        [[ -n "$out_line" ]] || fail "Critical binary '/$crit' disappeared from output system.tar.xz!"
        base_mode="$(awk '{print $1}' <<< "$base_line")"
        out_mode="$(awk '{print $1}' <<< "$out_line")"
        out_owner="$(awk '{print $2}' <<< "$out_line")"
        [[ "$out_owner" == "root/root" || "$out_owner" == "0/0" ]] \
            || fail "Critical binary '/$crit' owner changed to '$out_owner'"
        [[ "$out_mode" == "$base_mode" ]] \
            || fail "Critical binary '/$crit' mode changed! (base='$base_mode', out='$out_mode')"
        pass "Critical binary '/$crit' preserved ($out_mode $out_owner)"
    fi
done

# 6 / 7. AIDA-X vs Starless checks
if [[ "$IS_AIDAX" -eq 1 ]]; then
    # Explicitly assert root/root (0/0) ownership on all installed AIDA-X paths
    BAD_AIDAX_OWNER="$(awk '
        function norm(p) { sub(/^\.\//, "", p); sub(/^\//, "", p); return p }
        {
            p = norm($6)
            if ((p == "usr/bin/aidadx-dwarf-daemon" ||
                 p == "usr/bin/aidadx-dwarf.run" ||
                 p ~ /^usr\/share\/aidax(\/|$)/ ||
                 p == "etc/aidax-os-release" ||
                 p == "etc/systemd/system/aidadx-dwarf.service") &&
                $2 != "root/root" && $2 != "0/0") {
                print
            }
        }
    ' "$OUT_LIST")"
    if [[ -n "$BAD_AIDAX_OWNER" ]]; then
        echo "$BAD_AIDAX_OWNER" | head -n 20 >&2
        fail "Non-root/root ownership found on installed AIDA-X paths!"
    fi

    # Daemon binary
    daemon_line="$(lookup_tar_entry "$OUT_LIST" "usr/bin/aidadx-dwarf-daemon")"
    [[ -n "$daemon_line" ]] || fail "Missing /usr/bin/aidadx-dwarf-daemon in system.tar.xz"
    daemon_mode="$(awk '{print $1}' <<< "$daemon_line")"
    [[ "$daemon_mode" == "-rwxr-xr-x" ]] || fail "/usr/bin/aidadx-dwarf-daemon mode is '$daemon_mode' (expected -rwxr-xr-x)"

    # Wrapper script
    run_line="$(lookup_tar_entry "$OUT_LIST" "usr/bin/aidadx-dwarf.run")"
    [[ -n "$run_line" ]] || fail "Missing /usr/bin/aidadx-dwarf.run in system.tar.xz"
    run_mode="$(awk '{print $1}' <<< "$run_line")"
    [[ "$run_mode" == "-rwxr-xr-x" ]] || fail "/usr/bin/aidadx-dwarf.run mode is '$run_mode' (expected -rwxr-xr-x)"

    # Web UI index.html
    webui_line="$(lookup_tar_entry "$OUT_LIST" "usr/share/aidax/webui/index.html")"
    [[ -n "$webui_line" ]] || fail "Missing /usr/share/aidax/webui/index.html in system.tar.xz"
    webui_mode="$(awk '{print $1}' <<< "$webui_line")"
    [[ "$webui_mode" == -*r?? ]] || fail "/usr/share/aidax/webui/index.html is not world-readable ('$webui_mode')"

    # Release file
    rel_line="$(lookup_tar_entry "$OUT_LIST" "etc/aidax-os-release")"
    [[ -n "$rel_line" ]] || fail "Missing /etc/aidax-os-release in system.tar.xz"
    rel_mode="$(awk '{print $1}' <<< "$rel_line")"
    [[ "$rel_mode" == "-rw-r--r--" ]] || fail "/etc/aidax-os-release mode is '$rel_mode' (expected -rw-r--r--)"

    # Systemd unit file (anchored directive greps so commented-out lines fail)
    svc_line="$(lookup_tar_entry "$OUT_LIST" "etc/systemd/system/aidadx-dwarf.service")"
    [[ -n "$svc_line" ]] || fail "Missing /etc/systemd/system/aidadx-dwarf.service in system.tar.xz"
    svc_tar_path="$(awk '{print $6}' <<< "$svc_line")"
    svc_content="$(tar -xOf "$WORK_DIR/out/system.tar.xz" "$svc_tar_path")" \
        || fail "Failed to extract $svc_tar_path from system.tar.xz"
    grep -q '^After=.*boot-operations\.service' <<< "$svc_content" \
        || fail "aidadx-dwarf.service missing anchored After=.*boot-operations.service"
    grep -q '^After=.*jack2\.service' <<< "$svc_content" \
        || fail "aidadx-dwarf.service missing anchored After=.*jack2.service"
    grep -q '^Conflicts=.*hmi-update\.service' <<< "$svc_content" \
        || fail "aidadx-dwarf.service missing anchored Conflicts=.*hmi-update.service"

    # Systemd symlinks
    wants_line="$(lookup_tar_entry "$OUT_LIST" "etc/systemd/system/multi-user.target.wants/aidadx-dwarf.service")"
    [[ -n "$wants_line" ]] || fail "Missing multi-user.target.wants/aidadx-dwarf.service symlink"
    grep -q -- '-> \.\./aidadx-dwarf\.service$' <<< "$wants_line" \
        || fail "multi-user.target.wants/aidadx-dwarf.service does not point to ../aidadx-dwarf.service: $wants_line"

    modui_line="$(lookup_tar_entry "$OUT_LIST" "etc/systemd/system/mod-ui.service")"
    [[ -n "$modui_line" ]] || fail "Missing /etc/systemd/system/mod-ui.service mask symlink"
    grep -q -- '-> /dev/null$' <<< "$modui_line" \
        || fail "/etc/systemd/system/mod-ui.service is not masked to /dev/null: $modui_line"

    modhost_line="$(lookup_tar_entry "$OUT_LIST" "etc/systemd/system/mod-host.service")"
    [[ -n "$modhost_line" ]] || fail "Missing /etc/systemd/system/mod-host.service mask symlink"
    grep -q -- '-> /dev/null$' <<< "$modhost_line" \
        || fail "/etc/systemd/system/mod-host.service is not masked to /dev/null: $modhost_line"

    pass "AIDA-X OS files, wrapper, Web UI, release file, and systemd units/symlinks verified"

    if [[ "$SKIP_ABI" -eq 0 ]]; then
        daemon_tar_path="$(awk '{print $6}' <<< "$daemon_line")"
        tar -xJf "$WORK_DIR/out/system.tar.xz" -C "$WORK_DIR" "$daemon_tar_path" \
            || fail "Failed to extract $daemon_tar_path for ABI check"
        "$SCRIPT_DIR/build-aidax-daemon.sh" --check-abi "$WORK_DIR/$daemon_tar_path" \
            || fail "ELF ABI verification failed for /usr/bin/aidadx-dwarf-daemon"
        pass "ELF ABI verified for /usr/bin/aidadx-dwarf-daemon"
    else
        echo "[INFO] Skipping ELF ABI check (--skip-abi)"
    fi
else
    for leaked_path in etc/systemd/system/aidadx-dwarf.service usr/bin/aidadx-dwarf-daemon usr/bin/aidadx-dwarf.run; do
        leaked_entry="$(lookup_tar_entry "$OUT_LIST" "$leaked_path")"
        if [[ -n "$leaked_entry" ]]; then
            fail "Non-AIDA-X (Starless) image leaked /$leaked_path: $leaked_entry"
        fi
    done
    pass "Non-AIDA-X (Starless) image isolation verified (no aidadx-dwarf service/daemon/wrapper)"
fi

echo "[OK] Image verification PASSED: $IMAGE_TAR"
