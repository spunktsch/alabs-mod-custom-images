---
id: TICKET-005
status: review
priority: medium
area: image
branch: feat/ticket-005-dwarf-image-builder
created: 2026-12-28
updated: 2026-12-28
---

# MOD Dwarf Image Integration & `aarch64-a35` Cross-Compilation

## Description
Integrate `aidadx-dwarf-daemon` (cross-compiled for `aarch64-a35`), its systemd service, bundled factory models/IRs, and `spunktsch/mod-dwarf-controller` firmware into `create-image moddwarf-new` so a single command produces a flashable, brick-proof `moddwarf-…-aidax1.tar` image.

## Acceptance Criteria
- [x] Cross-compilation build step for `aidadx-dwarf-daemon` (`aarch64-unknown-linux-gnu` targeting Cortex-A35) via `scripts/build-aidax-daemon.sh`
- [x] `rootfs.d/moddwarf-new/` overlay with `aidadx-dwarf.service`, default rigs, and upstream AIDA-X Web UI bundling
- [x] `create-image moddwarf-new` writes all rootfs files strictly through `asroot` (`fakeroot`)
- [x] Recovery / USB update mode (`Footswitch A` + `Knob 1`) verified intact (`restore.tar.xz` untouched)
- [x] Deterministic versioning `v{base-mod-version}-aidax{N}` (`aidax*` hook in `create-image`, `/etc/aidax-os-release`)

## Checklist
- [x] Feature branch created off `aidax-dwarf`
- [x] Cross-compile preflight, bash syntax, and host release build verified
- [x] PR created against `aidax-dwarf`
