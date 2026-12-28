---
id: TICKET-005
status: backlog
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
- [ ] Cross-compilation build step for `aidadx-dwarf-daemon` (`aarch64-unknown-linux-gnu` targeting Cortex-A35)
- [ ] `rootfs.d/moddwarf-new/` overlay with `aidadx-dwarf.service`, default rigs, and factory AIDA-X model/IR assets
- [ ] `create-image moddwarf-new` writes all rootfs files strictly through `asroot` (`fakeroot`)
- [ ] Recovery / USB update mode (`Footswitch A` + `Knob 1`) verified intact
- [ ] Deterministic versioning `v{base-mod-version}-aidax{N}`

## Checklist
- [ ] Feature branch created off `aidax-dwarf`
- [ ] Cross-compile & image build verified
- [ ] PR created against `aidax-dwarf`
