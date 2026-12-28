#!/usr/bin/env bash
set -euo pipefail

# Comprehensive automated verification suite for brick-proof MOD Dwarf AIDA-X OS firmware images.
#
# Runs:
#   1. Static syntax & systemd unit checks
#   2. Rust daemon unit tests (including Linux PTY termios, send_restore, and HTTP enter-update-mode)
#   3. ELF ABI gate tests (AArch64 + GLIBC <= 2.27 + GLIBCXX <= 3.4.28, positive & negative)
#   4. Mock MOD Dwarf base .tar end-to-end assembly tests (positive AIDA-X, Starless isolation, 4 negative tests)
#   5. mod-hw-emulator hardware firmware & recovery tests (boot, Footswitch A+Knob 1 recovery, CMD_RESTORE,
#      Shift long-press Settings access, and live daemon <-> emulator TCP integration)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
EMU_DIR="$REPO_ROOT/../mod-hw-emulator"
WEBUI_DIR="${AIDAX_WEBUI_DIR:-$REPO_ROOT/../AIDA-X/docs/ui-preview}"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/test-dwarf-image.XXXXXX")"
PIDS=()

cleanup() {
    for pid in "${PIDS[@]:-}"; do
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

PASS_COUNT=0
pass() {
    PASS_COUNT=$((PASS_COUNT + 1))
    echo "[PASS] $*"
}

fail() {
    echo "[FAIL] $*" >&2
    exit 1
}

section() {
    echo ""
    echo "================================================================"
    echo " $*"
    echo "================================================================"
}

# Root-ownership helper: prefer real fakeroot if available, else Linux unshare -r (user namespace uid=0/gid=0)
if command -v fakeroot >/dev/null 2>&1; then
    ROOT_MODE="fakeroot"
elif command -v unshare >/dev/null 2>&1 && unshare -r id -u 2>/dev/null | grep -qx '0'; then
    ROOT_MODE="unshare"
else
    fail "Neither 'fakeroot' nor 'unshare -r' is available for root-ownership assembly tests."
fi
echo "[INFO] Using root-ownership test runner: $ROOT_MODE"

run_as_root_script() {
    local script_path="$1"
    if [[ "$ROOT_MODE" == "fakeroot" ]]; then
        fakeroot -- bash "$script_path"
    else
        unshare -r bash "$script_path"
    fi
}

# ---------------------------------------------------------------------------
section "1. Static Syntax & Systemd Unit Checks"
# ---------------------------------------------------------------------------
bash -n "$REPO_ROOT/create-image"
bash -n "$REPO_ROOT/scripts/build-aidax-daemon.sh"
bash -n "$REPO_ROOT/scripts/verify-dwarf-image.sh"
bash -n "$REPO_ROOT/scripts/test-dwarf-image.sh"
sh -n "$REPO_ROOT/rootfs.d/moddwarf-aidax/usr/bin/aidadx-dwarf.run"
pass "All shell scripts pass bash -n / sh -n"

UNIT_FILE="$REPO_ROOT/rootfs.d/moddwarf-aidax/etc/systemd/system/aidadx-dwarf.service"
[[ -f "$UNIT_FILE" ]] || fail "Missing $UNIT_FILE"
[[ ! -e "$REPO_ROOT/rootfs.d/moddwarf-new/etc/systemd/system/aidadx-dwarf.service" ]] \
    || fail "aidadx-dwarf.service must NOT live in unconditional rootfs.d/moddwarf-new/"

if command -v systemd-analyze >/dev/null 2>&1; then
    SA_OUT="$(systemd-analyze verify "$UNIT_FILE" 2>&1 || true)"
    # Filter only the expected host-path warning for /usr/bin/aidadx-dwarf.run not existing on dev host
    SA_REAL_ERRS="$(grep -v 'Command /usr/bin/aidadx-dwarf.run is not executable: No such file or directory' <<< "$SA_OUT" | grep -v '^[[:space:]]*$' || true)"
    if [[ -n "$SA_REAL_ERRS" ]]; then
        echo "$SA_REAL_ERRS" >&2
        fail "systemd-analyze verify reported unexpected errors on aidadx-dwarf.service"
    fi
    pass "systemd-analyze verify passed on aidadx-dwarf.service"
fi

grep -q 'After=boot-operations\.service mod-system-control\.service jack2\.service network\.target' "$UNIT_FILE" \
    || fail "aidadx-dwarf.service missing required After= ordering"
grep -q 'Conflicts=hmi-update\.service' "$UNIT_FILE" \
    || fail "aidadx-dwarf.service missing Conflicts=hmi-update.service"
grep -q 'StartLimitIntervalSec=60' "$UNIT_FILE" \
    || fail "aidadx-dwarf.service missing StartLimitIntervalSec=60"
grep -q 'StartLimitBurst=10' "$UNIT_FILE" \
    || fail "aidadx-dwarf.service missing StartLimitBurst=10"
pass "aidadx-dwarf.service directives verified"

# Verify aidadx-dwarf.run tolerates an env file ending in a failing optional conditional
WRAP_TEST_DIR="$WORK_DIR/wrap_test"
mkdir -p "$WRAP_TEST_DIR/etc" "$WRAP_TEST_DIR/mnt/config" "$WRAP_TEST_DIR/usr/bin"
cat > "$WRAP_TEST_DIR/etc/mod-hardware-descriptor.env" <<'ENVEOF'
MOD_HMI_SERIAL_PORT=/dev/ttyS1
MOD_HMI_BAUD_RATE=1500000
ENVEOF
cat > "$WRAP_TEST_DIR/mnt/config/environment.sh" <<'ENVEOF'
MOD_DEVICE_WEBSERVER_PORT=8080
[ -f /nonexistent_optional_aidax_flag ] && export OPTIONAL_FLAG=1
ENVEOF
cat > "$WRAP_TEST_DIR/usr/bin/aidadx-dwarf-daemon" <<'MOCKEOF'
#!/bin/sh
echo "MOCK_DAEMON_ARGS:$*"
MOCKEOF
chmod 755 "$WRAP_TEST_DIR/usr/bin/aidadx-dwarf-daemon"
sed -e "s|/etc/mod-hardware-descriptor.env|$WRAP_TEST_DIR/etc/mod-hardware-descriptor.env|g" \
    -e "s|/mnt/config/environment.sh|$WRAP_TEST_DIR/mnt/config/environment.sh|g" \
    -e "s|/usr/bin/aidadx-dwarf-daemon|$WRAP_TEST_DIR/usr/bin/aidadx-dwarf-daemon|g" \
    "$REPO_ROOT/rootfs.d/moddwarf-aidax/usr/bin/aidadx-dwarf.run" > "$WRAP_TEST_DIR/aidadx-dwarf.run"
chmod 755 "$WRAP_TEST_DIR/aidadx-dwarf.run"
WRAP_OUT="$("$WRAP_TEST_DIR/aidadx-dwarf.run")"
grep -q -- 'MOCK_DAEMON_ARGS:--hmi-addr /dev/ttyS1 --hmi-baud 1500000 --http-addr 0.0.0.0:8080' <<< "$WRAP_OUT" \
    || fail "aidadx-dwarf.run failed or aborted on failing conditional in environment.sh (got: $WRAP_OUT)"
pass "aidadx-dwarf.run survives env file ending in failing conditional and execs daemon"

# ---------------------------------------------------------------------------
section "2. Rust Daemon Unit Tests (termios PTY, send_restore, HTTP restore)"
# ---------------------------------------------------------------------------
cargo test --manifest-path "$REPO_ROOT/daemon/Cargo.toml"
pass "cargo test --manifest-path daemon/Cargo.toml passed"

# ---------------------------------------------------------------------------
section "3. ELF ABI Gate Tests"
# ---------------------------------------------------------------------------
# Negative: host x86_64 binary MUST be rejected
if "$REPO_ROOT/scripts/build-aidax-daemon.sh" --check-abi /bin/sh >/dev/null 2>&1; then
    fail "ABI gate accepted host /bin/sh (x86_64) — should have rejected!"
fi
pass "ABI gate rejected host x86_64 binary (/bin/sh)"

# Generate synthetic AArch64 ELF64 test binaries with real .gnu.version_r sections
MOCK_AARCH64_ELF="$WORK_DIR/mock-aarch64-daemon"
MOCK_TRUNCATED_ELF="$WORK_DIR/mock-aarch64-truncated"
MOCK_RELR_ELF="$WORK_DIR/mock-aarch64-relr"
MOCK_CXXABI_BAD_ELF="$WORK_DIR/mock-aarch64-cxxabi-1.3.13"
python3 - "$MOCK_AARCH64_ELF" "$MOCK_TRUNCATED_ELF" "$MOCK_RELR_ELF" "$MOCK_CXXABI_BAD_ELF" <<'PY'
import struct, sys

def build_aarch64_elf(versions):
    shstrtab = b"\x00.shstrtab\x00.dynstr\x00.gnu.version_r\x00"
    dynstr = b"\x00libc.so.6\x00"
    ver_offsets = []
    for v in versions:
        ver_offsets.append(len(dynstr))
        dynstr += v.encode("ascii") + b"\x00"

    verneed = struct.pack("<HHIII", 1, len(versions), 1, 16, 0)
    vernaux = b""
    for idx, off in enumerate(ver_offsets):
        nxt = 16 if idx + 1 < len(ver_offsets) else 0
        vernaux += struct.pack("<IHHII", 0, 0, idx + 2, off, nxt)
    ver_sec = verneed + vernaux

    # Layout: [ELF header 64B][shstrtab][dynstr][ver_sec][4x Shdr 64B]
    off_shstr = 64
    off_dynstr = off_shstr + len(shstrtab)
    off_ver = off_dynstr + len(dynstr)
    pad = (8 - (off_ver + len(ver_sec)) % 8) % 8
    shoff = off_ver + len(ver_sec) + pad

    e_ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\x00" * 8
    ehdr = struct.pack(
        "<16sHHIQQQIHHHHHH",
        e_ident, 2, 183, 1, 0, 0, shoff, 0, 64, 0, 0, 64, 4, 1
    )
    sh_null = struct.pack("<IIQQQQIIQQ", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    sh_shstr = struct.pack("<IIQQQQIIQQ", 1, 3, 0, 0, off_shstr, len(shstrtab), 0, 0, 1, 0)
    sh_dynstr = struct.pack("<IIQQQQIIQQ", 11, 3, 0, 0, off_dynstr, len(dynstr), 0, 0, 1, 0)
    sh_ver = struct.pack("<IIQQQQIIQQ", 19, 0x6ffffffe, 0, 0, off_ver, len(ver_sec), 2, 1, 8, 0)
    return ehdr + shstrtab + dynstr + ver_sec + (b"\x00" * pad) + sh_null + sh_shstr + sh_dynstr + sh_ver

good = build_aarch64_elf(["GLIBC_2.17", "GLIBC_2.27", "GLIBCXX_3.4.28", "CXXABI_1.3.12"])
bad_relr = build_aarch64_elf(["GLIBC_2.17", "GLIBC_ABI_DT_RELR"])
bad_cxxabi = build_aarch64_elf(["GLIBC_2.27", "GLIBCXX_3.4.28", "CXXABI_1.3.13"])

with open(sys.argv[1], "wb") as f:
    f.write(good)
with open(sys.argv[2], "wb") as f:
    f.write(good[:64])  # Truncated 64-byte ELF header whose section table is missing
with open(sys.argv[3], "wb") as f:
    f.write(bad_relr)
with open(sys.argv[4], "wb") as f:
    f.write(bad_cxxabi)
PY
chmod 755 "$MOCK_AARCH64_ELF" "$MOCK_TRUNCATED_ELF" "$MOCK_RELR_ELF" "$MOCK_CXXABI_BAD_ELF"

"$REPO_ROOT/scripts/build-aidax-daemon.sh" --check-abi "$MOCK_AARCH64_ELF"
pass "ABI gate accepted valid AArch64 ELF (GLIBC_2.27 + GLIBCXX_3.4.28 + CXXABI_1.3.12)"

if "$REPO_ROOT/scripts/build-aidax-daemon.sh" --check-abi "$MOCK_TRUNCATED_ELF" >/dev/null 2>&1; then
    fail "ABI gate accepted truncated 64-byte AArch64 ELF — should have rejected!"
fi
pass "ABI gate rejected truncated 64-byte AArch64 ELF"

if "$REPO_ROOT/scripts/build-aidax-daemon.sh" --check-abi "$MOCK_RELR_ELF" >/dev/null 2>&1; then
    fail "ABI gate accepted GLIBC_ABI_DT_RELR — should have rejected!"
fi
pass "ABI gate rejected GLIBC_ABI_DT_RELR"

if "$REPO_ROOT/scripts/build-aidax-daemon.sh" --check-abi "$MOCK_CXXABI_BAD_ELF" >/dev/null 2>&1; then
    fail "ABI gate accepted CXXABI_1.3.13 — should have rejected!"
fi
pass "ABI gate rejected CXXABI_1.3.13"

# Direct unit test of version_le comparator inside build-aidax-daemon.sh
bash -c '
    eval "$(sed -n "/^version_le()/,/^}/p" "'"$REPO_ROOT/scripts/build-aidax-daemon.sh"'")"
    version_le "2.17" "2.27" || exit 1
    version_le "2.27" "2.27" || exit 1
    ! version_le "2.28" "2.27" || exit 1
    ! version_le "2.39" "2.27" || exit 1
    version_le "3.4.28" "3.4.28" || exit 1
    ! version_le "3.4.29" "3.4.28" || exit 1
    version_le "1.3.12" "1.3.12" || exit 1
    ! version_le "1.3.13" "1.3.12" || exit 1
'
pass "ABI version_le comparator verified (<= 2.27 / <= 3.4.28 / <= 1.3.12)"

# ---------------------------------------------------------------------------
section "4. Mock MOD Dwarf Base .tar End-to-End Assembly Tests (A–F)"
# ---------------------------------------------------------------------------
MOCK_DIR="$WORK_DIR/mock-image"
mkdir -p "$MOCK_DIR"
BASE_TAR="$MOCK_DIR/mock-moddwarf-1.14.0.3370.tar"
AIDAX_TAR="$MOCK_DIR/mock-moddwarf-1.14.0.3370-aidax1.tar"
STARLESS_TAR="$MOCK_DIR/mock-moddwarf-1.14.0.3370-starless1.tar"

# Build synthetic MOD Dwarf base .tar with root/root ownership, 8 KiB MCU bin (outer + inner), and setuid 4755 /sbin/reboot & /bin/busybox
cat > "$MOCK_DIR/build_mock_base.sh" <<EOF
set -euo pipefail
BASE_ROOT="$MOCK_DIR/base_rootfs"
BASE_STAGE="$MOCK_DIR/base_stage"
mkdir -p "\$BASE_ROOT"/{sbin,bin,etc/systemd/system,usr/lib,usr/share/mod/controller} "\$BASE_STAGE"

printf '#!/bin/sh\necho reboot\n' > "\$BASE_ROOT/sbin/reboot"
printf '#!/bin/sh\necho busybox\n' > "\$BASE_ROOT/bin/busybox"
chmod 4755 "\$BASE_ROOT/sbin/reboot" "\$BASE_ROOT/bin/busybox"
printf 'MOD_HMI_SERIAL_PORT=/dev/ttyS3\nMOD_HMI_BAUD_RATE=1500000\n' > "\$BASE_ROOT/etc/mod-hardware-descriptor.env"
touch "\$BASE_ROOT/usr/lib/libsystemd.so.0" "\$BASE_ROOT/usr/lib/libcap.so.2"
touch "\$BASE_ROOT/etc/systemd/system/jack2.service" \
      "\$BASE_ROOT/etc/systemd/system/mod-ui.service" \
      "\$BASE_ROOT/etc/systemd/system/mod-system-control.service"
dd if=/dev/zero bs=1024 count=8 status=none > "\$BASE_STAGE/mod-dwarf-controller.bin"
cp "\$BASE_STAGE/mod-dwarf-controller.bin" "\$BASE_ROOT/usr/share/mod/controller/mod-dwarf-controller.bin"
chown -R 0:0 "\$BASE_ROOT"
chmod 4755 "\$BASE_ROOT/sbin/reboot" "\$BASE_ROOT/bin/busybox"

tar -cpf - -C "\$BASE_ROOT" . | xz -c > "\$BASE_STAGE/system.tar.xz"
printf 'MOD_DWARF_RESTORE_PARTITION_SENTINEL_V1' | xz -c > "\$BASE_STAGE/restore.tar.xz"
cat > "\$BASE_STAGE/VERSIONS" <<VERS
version.build=1.14.0.3370
restore=deadbeef0123456789abcdef0123456789abcdef
platform=moddwarf
VERS
(
    cd "\$BASE_STAGE"
    sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS
)
tar -cf "$BASE_TAR" -C "\$BASE_STAGE" .
EOF
run_as_root_script "$MOCK_DIR/build_mock_base.sh"

# Test A: Positive AIDA-X assembly (mirroring create-image's aidax* block)
cat > "$MOCK_DIR/assemble_aidax.sh" <<EOF
set -euo pipefail
STAGE="$MOCK_DIR/aidax_stage"
SYS="$MOCK_DIR/aidax_sys"
mkdir -p "\$STAGE" "\$SYS"
tar -xf "$BASE_TAR" -C "\$STAGE"
tar -xpf "\$STAGE/system.tar.xz" -C "\$SYS"
rm -f "\$STAGE/system.tar.xz"

cp -r --preserve=mode "$REPO_ROOT/rootfs.d/moddwarf-aidax/." "\$SYS/"
chown -R 0:0 "\$SYS/etc/systemd/system/aidadx-dwarf.service" "\$SYS/usr/bin/aidadx-dwarf.run"
chmod 755 "\$SYS/usr/bin/aidadx-dwarf.run"
install -D -o 0 -g 0 -m 755 "$MOCK_AARCH64_ELF" "\$SYS/usr/bin/aidadx-dwarf-daemon"
install -d -o 0 -g 0 -m 755 "\$SYS/usr/share/aidax/webui"
tar -cf - -C "$WEBUI_DIR" . | tar -xf - -C "\$SYS/usr/share/aidax/webui" --no-same-owner --no-overwrite-dir
chown -R 0:0 "\$SYS/usr/share/aidax/webui"
chmod -R a+rX "\$SYS/usr/share/aidax/webui"
install -d -o 0 -g 0 -m 755 "\$SYS/etc/systemd/system/multi-user.target.wants"
ln -sf ../aidadx-dwarf.service "\$SYS/etc/systemd/system/multi-user.target.wants/aidadx-dwarf.service"
ln -sf /dev/null "\$SYS/etc/systemd/system/mod-ui.service"
ln -sf /dev/null "\$SYS/etc/systemd/system/mod-host.service"
install -o 0 -g 0 -m 644 /dev/stdin "\$SYS/etc/aidax-os-release" <<REL
AIDAX_OS_VERSION=1.14.0.3370-aidax1
AIDAX_OS_SYSTEM_REV=testrev
AIDAX_OS_CONTROLLER_REV=testctrl
REL

tar -cpf - -C "\$SYS" . | xz -c > "\$STAGE/system.tar.xz"
(
    cd "\$STAGE"
    sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS
)
tar -cf "$AIDAX_TAR" -C "\$STAGE" .
(cd "$MOCK_DIR" && sha1sum "$(basename "$AIDAX_TAR")" > "$(basename "$AIDAX_TAR").sha1")
EOF
run_as_root_script "$MOCK_DIR/assemble_aidax.sh"

"$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$AIDAX_TAR" --aidax
pass "Test A: Positive AIDA-X mock image assembly & verify-dwarf-image.sh PASSED"

# Test A2: Base-relative non-root ownership (pre-existing root/shadow in base .tar ALLOWED)
BASE_SHADOW_TAR="$MOCK_DIR/base-shadow.tar"
AIDAX_SHADOW_TAR="$MOCK_DIR/aidax-shadow.tar"
cat > "$MOCK_DIR/make_shadow_pair.sh" <<EOF
set -euo pipefail
mkdir -p "$MOCK_DIR/sh_file/etc" "$MOCK_DIR/sh_base" "$MOCK_DIR/sh_out"
printf 'root:*:19000:0:99999:7:::\n' > "$MOCK_DIR/sh_file/etc/shadow"
chmod 0640 "$MOCK_DIR/sh_file/etc/shadow"

tar -xf "$BASE_TAR" -C "$MOCK_DIR/sh_base"
xz -dc "$MOCK_DIR/sh_base/system.tar.xz" > "$MOCK_DIR/sh_base_sys.tar"
tar --owner=0 --group=42 --numeric-owner -rf "$MOCK_DIR/sh_base_sys.tar" -C "$MOCK_DIR/sh_file" ./etc/shadow
xz -c "$MOCK_DIR/sh_base_sys.tar" > "$MOCK_DIR/sh_base/system.tar.xz"
(cd "$MOCK_DIR/sh_base" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BASE_SHADOW_TAR" -C "$MOCK_DIR/sh_base" .

tar -xf "$AIDAX_TAR" -C "$MOCK_DIR/sh_out"
xz -dc "$MOCK_DIR/sh_out/system.tar.xz" > "$MOCK_DIR/sh_out_sys.tar"
tar --owner=0 --group=42 --numeric-owner -rf "$MOCK_DIR/sh_out_sys.tar" -C "$MOCK_DIR/sh_file" ./etc/shadow
xz -c "$MOCK_DIR/sh_out_sys.tar" > "$MOCK_DIR/sh_out/system.tar.xz"
(cd "$MOCK_DIR/sh_out" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$AIDAX_SHADOW_TAR" -C "$MOCK_DIR/sh_out" .
EOF
run_as_root_script "$MOCK_DIR/make_shadow_pair.sh"
"$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_SHADOW_TAR" --image "$AIDAX_SHADOW_TAR" --aidax
pass "Test A2: Pre-existing non-root/root entry in base .tar (etc/shadow 0/42) ALLOWED"

# Test B: Non-AIDA-X Starless isolation
cp "$BASE_TAR" "$STARLESS_TAR"
"$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$STARLESS_TAR"
pass "Test B: Non-AIDA-X Starless isolation PASSED (no aidadx-dwarf service/daemon/wrapper leaked)"

# Test C: Negative — newly-introduced non-root ownership in system.tar.xz MUST FAIL
BAD_OWNER_TAR="$MOCK_DIR/bad-owner.tar"
cat > "$MOCK_DIR/make_bad_owner.sh" <<EOF
set -euo pipefail
STAGE="$MOCK_DIR/bad_owner_stage"
SYS="$MOCK_DIR/bad_owner_sys"
mkdir -p "\$STAGE" "\$SYS"
tar -xf "$AIDAX_TAR" -C "\$STAGE"
tar -xpf "\$STAGE/system.tar.xz" -C "\$SYS"
tar -cpf "$MOCK_DIR/sys_tmp.tar" -C "\$SYS" .
tar --owner=1000 --group=1000 -rf "$MOCK_DIR/sys_tmp.tar" -C "$REPO_ROOT" README.md
xz -c "$MOCK_DIR/sys_tmp.tar" > "\$STAGE/system.tar.xz"
(cd "\$STAGE" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_OWNER_TAR" -C "\$STAGE" .
EOF
run_as_root_script "$MOCK_DIR/make_bad_owner.sh"
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_OWNER_TAR" --aidax >/dev/null 2>&1; then
    fail "Test C: verify-dwarf-image.sh FAILED to reject newly-introduced non-root owned file in system.tar.xz!"
fi
pass "Test C: Negative test (newly-introduced non-root ownership) correctly REJECTED"

# Test D: Negative — lost setuid on /sbin/reboot MUST FAIL
BAD_SETUID_TAR="$MOCK_DIR/bad-setuid.tar"
cat > "$MOCK_DIR/make_bad_setuid.sh" <<EOF
set -euo pipefail
STAGE="$MOCK_DIR/bad_setuid_stage"
SYS="$MOCK_DIR/bad_setuid_sys"
mkdir -p "\$STAGE" "\$SYS"
tar -xf "$AIDAX_TAR" -C "\$STAGE"
tar -xpf "\$STAGE/system.tar.xz" -C "\$SYS"
chmod 0755 "\$SYS/sbin/reboot"
tar -cpf - -C "\$SYS" . | xz -c > "\$STAGE/system.tar.xz"
(cd "\$STAGE" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_SETUID_TAR" -C "\$STAGE" .
EOF
run_as_root_script "$MOCK_DIR/make_bad_setuid.sh"
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_SETUID_TAR" --aidax >/dev/null 2>&1; then
    fail "Test D: verify-dwarf-image.sh FAILED to reject stripped setuid on /sbin/reboot!"
fi
pass "Test D: Negative test (lost setuid on /sbin/reboot) correctly REJECTED"

# Test E: Negative — tampered restore.tar.xz MUST FAIL
BAD_RESTORE_TAR="$MOCK_DIR/bad-restore.tar"
mkdir -p "$MOCK_DIR/bad_restore_stage"
tar -xf "$AIDAX_TAR" -C "$MOCK_DIR/bad_restore_stage"
printf 'X' >> "$MOCK_DIR/bad_restore_stage/restore.tar.xz"
(cd "$MOCK_DIR/bad_restore_stage" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_RESTORE_TAR" -C "$MOCK_DIR/bad_restore_stage" .
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_RESTORE_TAR" --aidax >/dev/null 2>&1; then
    fail "Test E: verify-dwarf-image.sh FAILED to reject tampered restore.tar.xz!"
fi
pass "Test E: Negative test (tampered restore.tar.xz) correctly REJECTED"

# Test F: Negative — corrupted SHA1SUMS MUST FAIL
BAD_SHA_TAR="$MOCK_DIR/bad-sha.tar"
mkdir -p "$MOCK_DIR/bad_sha_stage"
tar -xf "$AIDAX_TAR" -C "$MOCK_DIR/bad_sha_stage"
sed -i '1s/^[0-9a-f]/0/' "$MOCK_DIR/bad_sha_stage/SHA1SUMS"
# Ensure first char actually changed
if cmp -s "$MOCK_DIR/bad_sha_stage/SHA1SUMS" <(tar -xOf "$AIDAX_TAR" ./SHA1SUMS); then
    sed -i '1s/^[0-9a-f]/1/' "$MOCK_DIR/bad_sha_stage/SHA1SUMS"
fi
tar -cf "$BAD_SHA_TAR" -C "$MOCK_DIR/bad_sha_stage" .
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_SHA_TAR" --aidax >/dev/null 2>&1; then
    fail "Test F: verify-dwarf-image.sh FAILED to reject corrupted SHA1SUMS!"
fi
pass "Test F: Negative test (corrupted SHA1SUMS) correctly REJECTED"

# Test F2: Negative — 0-byte mod-dwarf-controller.bin MUST FAIL
BAD_MCU_TAR="$MOCK_DIR/bad-mcu.tar"
mkdir -p "$MOCK_DIR/bad_mcu_stage"
tar -xf "$AIDAX_TAR" -C "$MOCK_DIR/bad_mcu_stage"
: > "$MOCK_DIR/bad_mcu_stage/mod-dwarf-controller.bin"
(cd "$MOCK_DIR/bad_mcu_stage" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_MCU_TAR" -C "$MOCK_DIR/bad_mcu_stage" .
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_MCU_TAR" --aidax >/dev/null 2>&1; then
    fail "Test F2: verify-dwarf-image.sh FAILED to reject 0-byte mod-dwarf-controller.bin!"
fi
pass "Test F2: Negative test (0-byte mod-dwarf-controller.bin) correctly REJECTED"

# Test F3: Negative — missing mod-host.service mask symlink MUST FAIL
BAD_MODHOST_TAR="$MOCK_DIR/bad-modhost.tar"
cat > "$MOCK_DIR/make_bad_modhost.sh" <<EOF
set -euo pipefail
STAGE="$MOCK_DIR/bad_modhost_stage"
SYS="$MOCK_DIR/bad_modhost_sys"
mkdir -p "\$STAGE" "\$SYS"
tar -xf "$AIDAX_TAR" -C "\$STAGE"
tar -xpf "\$STAGE/system.tar.xz" -C "\$SYS"
rm -f "\$SYS/etc/systemd/system/mod-host.service"
tar -cpf - -C "\$SYS" . | xz -c > "\$STAGE/system.tar.xz"
(cd "\$STAGE" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_MODHOST_TAR" -C "\$STAGE" .
EOF
run_as_root_script "$MOCK_DIR/make_bad_modhost.sh"
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_MODHOST_TAR" --aidax >/dev/null 2>&1; then
    fail "Test F3: verify-dwarf-image.sh FAILED to reject missing mod-host.service mask!"
fi
pass "Test F3: Negative test (missing mod-host.service mask) correctly REJECTED"

# Test F4: Negative — commented-out # After=boot-operations.service MUST FAIL
BAD_UNIT_TAR="$MOCK_DIR/bad-unit.tar"
cat > "$MOCK_DIR/make_bad_unit.sh" <<EOF
set -euo pipefail
STAGE="$MOCK_DIR/bad_unit_stage"
SYS="$MOCK_DIR/bad_unit_sys"
mkdir -p "\$STAGE" "\$SYS"
tar -xf "$AIDAX_TAR" -C "\$STAGE"
tar -xpf "\$STAGE/system.tar.xz" -C "\$SYS"
sed -i 's/^After=/# After=/' "\$SYS/etc/systemd/system/aidadx-dwarf.service"
tar -cpf - -C "\$SYS" . | xz -c > "\$STAGE/system.tar.xz"
(cd "\$STAGE" && sha1sum mod-dwarf-controller.bin restore.tar.xz system.tar.xz VERSIONS > SHA1SUMS)
tar -cf "$BAD_UNIT_TAR" -C "\$STAGE" .
EOF
run_as_root_script "$MOCK_DIR/make_bad_unit.sh"
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_UNIT_TAR" --aidax >/dev/null 2>&1; then
    fail "Test F4: verify-dwarf-image.sh FAILED to reject commented-out # After=boot-operations.service!"
fi
pass "Test F4: Negative test (commented-out # After=boot-operations.service) correctly REJECTED"

# Test F5: Negative — extra unexpected file in outer .tar MUST FAIL
BAD_EXTRA_TAR="$MOCK_DIR/bad-extra.tar"
mkdir -p "$MOCK_DIR/bad_extra_stage"
tar -xf "$AIDAX_TAR" -C "$MOCK_DIR/bad_extra_stage"
printf 'rogue\n' > "$MOCK_DIR/bad_extra_stage/rogue_extra_file.bin"
tar -cf "$BAD_EXTRA_TAR" -C "$MOCK_DIR/bad_extra_stage" .
if "$REPO_ROOT/scripts/verify-dwarf-image.sh" --base "$BASE_TAR" --image "$BAD_EXTRA_TAR" --aidax >/dev/null 2>&1; then
    fail "Test F5: verify-dwarf-image.sh FAILED to reject extra unexpected file in outer .tar!"
fi
pass "Test F5: Negative test (extra unexpected file in outer .tar) correctly REJECTED"

# ---------------------------------------------------------------------------
section "5. mod-hw-emulator Hardware Firmware & Recovery Tests (G–K)"
# ---------------------------------------------------------------------------
make -C "$EMU_DIR" FW_DWARF="$REPO_ROOT/mod-dwarf-controller"
MHE_RUN="$EMU_DIR/build/mhe-run"
FW_SO="$EMU_DIR/build/fw-dwarf.so"
[[ -x "$MHE_RUN" && -f "$FW_SO" ]] || fail "mod-hw-emulator build artifacts missing"

# Test G: Normal boot -> AIDA-X UI & LEDs active
OUT_G="$("$MHE_RUN" --state "$WORK_DIR/mhe_g" "$FW_SO" \
    "wait 800" "send webgui boot 4 0 0 0 0 0" "wait 1200" "leds")"
grep -q '\[webgui\] r 0' <<< "$OUT_G" || fail "Test G: missing webgui boot ack 'r 0'"
grep -q 'led MOD[[:space:]]\+#00ff00' <<< "$OUT_G" || fail "Test G: MOD LED not green after AIDA-X boot"
pass "Test G: Normal boot into AIDA-X UI & LEDs verified"

# Test H: Hardware Recovery (Footswitch A + Knob 1 at power-on)
OUT_H="$("$MHE_RUN" --state "$WORK_DIR/mhe_h" "$FW_SO" \
    "press footswitcha" "press knob1" "wait 400" "send cli U-Boot" "wait 200" "send cli Hit any key" "wait 1200")"
grep -q '\[cli\] run loadbootenv' <<< "$OUT_H" || fail "Test H: missing 'run loadbootenv'"
grep -q '\[cli\] setenv extraargs mod_restore=debug' <<< "$OUT_H" || fail "Test H: missing 'setenv extraargs mod_restore=debug'"
grep -q '\[cli\] run boot_restore' <<< "$OUT_H" || fail "Test H: missing 'run boot_restore'"
pass "Test H: Hardware recovery (Footswitch A + Knob 1 -> run boot_restore) verified"

# Test H2: Hardware MaskROM Recovery (Footswitch C + Knob 3 at power-on)
OUT_H2="$("$MHE_RUN" --state "$WORK_DIR/mhe_h2" "$FW_SO" \
    "press footswitchc" "press knob3" "wait 400" "send cli U-Boot" "wait 200" "send cli Hit any key" "wait 1200")"
grep -q '\[cli\] run boot_maskrom' <<< "$OUT_H2" || { echo "$OUT_H2" >&2; fail "Test H2: missing 'run boot_maskrom'"; }
pass "Test H2: Hardware MaskROM recovery (Footswitch C + Knob 3 -> run boot_maskrom) verified"

# Test I: CMD_RESTORE over webgui -> reboot + run boot_restore on U-Boot
OUT_I="$("$MHE_RUN" --state "$WORK_DIR/mhe_i" "$FW_SO" \
    "wait 800" "send webgui boot 4 0 0 0 0 0" "wait 3000" \
    "send webgui restore" "wait 600" \
    "send cli U-Boot" "wait 200" "send cli Hit any key" "wait 1200")"
grep -q '\[cli\] reboot' <<< "$OUT_I" || fail "Test I: CMD_RESTORE did not emit 'reboot' on cli"
grep -q '\[cli\] run boot_restore' <<< "$OUT_I" || fail "Test I: CMD_RESTORE did not emit 'run boot_restore' on U-Boot"
pass "Test I: In-OS CMD_RESTORE over webgui -> reboot -> run boot_restore verified"

# Test J: On-device Settings / SYSTEM UPGRADE via Shift long-press + clean exit (screen PNG & knob check)
SNAP_BEFORE="$WORK_DIR/test_j_before.png"
SNAP_AFTER="$WORK_DIR/test_j_after.png"
OUT_J="$("$MHE_RUN" --state "$WORK_DIR/mhe_j" "$FW_SO" \
    "wait 1000" "send webgui boot 4 0 0 0 0 0" "wait 3500" \
    "snap $SNAP_BEFORE" \
    "press shift" "wait 1500" "release shift" "wait 400" "leds" \
    "click shift" "wait 400" "snap $SNAP_AFTER" "leds" \
    "turn knob1 1" "wait 200")"
# First leds block (MODE_SHIFT): Footswitch A/C & Knob 3 are #000000 (off); exiting emits [system] sys_ams
# Second leds block (returned to AIDA-X MODE_CONTROL): Footswitch A = #00ff00, screen identical to SNAP_BEFORE, and knob1 emits ax_p
grep -qE 'led Knob 3[[:space:]]+#000000' <<< "$OUT_J" || { echo "$OUT_J" >&2; fail "Test J: Shift long-press did not open Shift/Settings menu"; }
grep -qE 'led Footswitch A[[:space:]]+#000000' <<< "$OUT_J" || { echo "$OUT_J" >&2; fail "Test J: Footswitch A LED not off in Shift menu"; }
grep -q '\[system\] sys_ams' <<< "$OUT_J" || { echo "$OUT_J" >&2; fail "Test J: exiting Shift menu did not emit sys_ams"; }
grep -qE 'led Footswitch A[[:space:]]+#00ff00' <<< "$OUT_J" || { echo "$OUT_J" >&2; fail "Test J: Shift exit did not restore AIDA-X MODE_CONTROL"; }
cmp -s "$SNAP_BEFORE" "$SNAP_AFTER" || fail "Test J: LCD screen after exiting Settings differs from home screen before Shift hold (spurious Block Picker?)"
grep -q '\[webgui\] ax_p' <<< "$OUT_J" || { echo "$OUT_J" >&2; fail "Test J: turn knob1 1 after exiting Settings did not emit '[webgui] ax_p'"; }
pass "Test J: On-device Shift long-press Settings menu, byte-identical screen restore, & knob control verified"

# Test K: Live Daemon <-> Emulator TCP Integration + POST /api/system/enter-update-mode
cargo build --manifest-path "$REPO_ROOT/daemon/Cargo.toml"
DAEMON_BIN="$REPO_ROOT/daemon/target/debug/aidadx-dwarf-daemon"
[[ -x "$DAEMON_BIN" ]] || fail "Test K: host daemon binary not found at $DAEMON_BIN"

# Pick two free ephemeral localhost ports
read -r HMI_PORT HTTP_PORT < <(python3 -c '
import socket
s1 = socket.socket(); s1.bind(("127.0.0.1", 0))
s2 = socket.socket(); s2.bind(("127.0.0.1", 0))
print(s1.getsockname()[1], s2.getsockname()[1])
s1.close(); s2.close()
')

MHE_LOG="$WORK_DIR/mhe_k.log"
DAEMON_LOG="$WORK_DIR/daemon_k.log"
"$MHE_RUN" --state "$WORK_DIR/mhe_k" --tcp "webgui=$HMI_PORT" "$FW_SO" "wait 12000" >"$MHE_LOG" 2>&1 &
PIDS+=($!)

# Wait for TCP webgui listener to come up
for _ in $(seq 1 30); do
    if python3 -c "import socket; s=socket.create_connection(('127.0.0.1', $HMI_PORT), 0.2); s.close()" 2>/dev/null; then
        break
    fi
    sleep 0.2
done

"$DAEMON_BIN" \
    --dummy-audio \
    --hmi-addr "tcp://127.0.0.1:$HMI_PORT" \
    --http-addr "127.0.0.1:$HTTP_PORT" \
    --webui-dir "$WEBUI_DIR" \
    --data-dir "$WORK_DIR/aidax-data" >"$DAEMON_LOG" 2>&1 &
PIDS+=($!)

# Wait for daemon HTTP server and emulated Linux CLI login (~3.5s)
STATE_JSON=""
for _ in $(seq 1 30); do
    if STATE_JSON="$(curl -fsS "http://127.0.0.1:$HTTP_PORT/api/state" 2>/dev/null)"; then
        break
    fi
    sleep 0.2
done
grep -q '"hmi_connected":true' <<< "$STATE_JSON" \
    || fail "Test K: /api/state did not report hmi_connected:true (got: $STATE_JSON)"

# Wait until mhe-run CLI login finishes so CMD_RESTORE emits reboot on cli
for _ in $(seq 1 25); do
    if grep -q 'export PS1=""' "$MHE_LOG" 2>/dev/null; then
        break
    fi
    sleep 0.2
done

RESTORE_RESP="$(curl -fsS -X POST "http://127.0.0.1:$HTTP_PORT/api/system/enter-update-mode")"
grep -q '"ok":true' <<< "$RESTORE_RESP" \
    || fail "Test K: POST /api/system/enter-update-mode failed (got: $RESTORE_RESP)"

# Verify MCU received CMD_RESTORE and emitted 'reboot' on cli
REBOOT_SEEN=0
for _ in $(seq 1 20); do
    if grep -q '\[cli\] reboot' "$MHE_LOG" 2>/dev/null; then
        REBOOT_SEEN=1
        break
    fi
    sleep 0.2
done
[[ "$REBOOT_SEEN" -eq 1 ]] || {
    echo "--- mhe_k.log ---" >&2
    cat "$MHE_LOG" >&2
    echo "--- daemon_k.log ---" >&2
    cat "$DAEMON_LOG" >&2
    fail "Test K: POST /api/system/enter-update-mode did not trigger '[cli] reboot' in emulator!"
}
pass "Test K: Live daemon <-> emulator TCP integration + POST /api/system/enter-update-mode verified"

echo ""
echo "================================================================"
echo " ALL $PASS_COUNT VERIFICATION CHECKS PASSED!"
echo "================================================================"
