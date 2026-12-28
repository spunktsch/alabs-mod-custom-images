---
id: TICKET-006
title: Wrap getrandom syscall for MOD Dwarf Buildroot libc-2.27 compatibility
area: daemon
status: review
branch: fix/ticket-006-dwarf-getrandom-compat
---

# TICKET-006: Wrap `getrandom` syscall for MOD Dwarf Buildroot `libc-2.27.so` compatibility

## Problem
On real MOD Dwarf hardware (`moddwarf-v1.14.1.1.tar`, kernel `6.1.15-rt7-moddwarf`), `aidadx-dwarf.service` failed to start with exit code 127:

```text
/usr/bin/aidadx-dwarf-daemon: relocation error: /usr/bin/aidadx-dwarf-daemon: symbol getrandom version GLIBC_2.25 not defined in file libc.so.6 with link time reference
```

MOD Dwarf's Buildroot `libc-2.27.so` does not export `getrandom@@GLIBC_2.25`, even though the kernel supports `SYS_getrandom`.

## Solution
- [x] Add `#[no_mangle] pub unsafe extern "C" fn __wrap_getrandom(...)` in `daemon/src/main.rs` forwarding directly to `libc::syscall(libc::SYS_getrandom, buf, buflen, flags)`.
- [x] Pass `-C link-arg=-Wl,--wrap=getrandom` in `scripts/build-aidax-daemon.sh` for `aarch64` builds.
- [x] Reject undefined `getrandom@GLIBC_*` dynamic symbol imports in `verify_dwarf_elf_abi()` (`scripts/build-aidax-daemon.sh`).
- [x] Verify live on physical MOD Dwarf hardware (`192.168.51.1`): `aidadx-dwarf.service` active, JACK 48 kHz + `LSTM_12_1` + IR loaded, `hmi_connected: true`, Companion Web UI live on port 80.
- [x] Build and verify `moddwarf-v1.14.1.1-aidax2.tar` with `scripts/verify-dwarf-image.sh`.
