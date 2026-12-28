---
id: TICKET-001
status: done
priority: high
area: hmi
branch: aidax-dwarf
created: 2026-12-28
updated: 2026-12-28
---

# Native AIDA-X 128×64 HMI Prototype & Controller Fork

## Description
Fork `sejerpz/mod-dwarf-controller` to `spunktsch/mod-dwarf-controller` (branch `aidax-dwarf`), wire it into `.gitmodules`, and implement the first set of native 128×64 ST7565P AIDA-X HMI screens verified live in `mod-hw-emulator`.

## Acceptance Criteria
- [x] `spunktsch/mod-dwarf-controller` fork created and linked in `.gitmodules` on branch `aidax-dwarf`
- [x] Emulator compatibility fixes for `MOD_HW_EMULATOR` builds
- [x] Native AIDA-X Boot Splash (`AX` emblem, triangle motifs, `AIDA-X OS`, Acid-Lime pilot LED)
- [x] Native AIDA-X AMP / Signal-Chain Main Screen (3 encoder columns, 3 subpages, 6-block strip, footswitch footer, 7 RGB LEDs)
- [x] Signal-Chain Block Selector (`Shift` button) & Fullscreen Chromatic Tuner (`A+B` chord)
- [x] All 5 screens visually verified via `mhe-run` PNG snapshots

## Implementation Notes
- Implemented in `mod-dwarf-controller/app/inc/mode_aidax.h` and `mod-dwarf-controller/app/src/mode_aidax.c`.
- Uses draw-black-then-`glcd_rect_invert` for pixel-accurate inverted badges across `Terminal3x5`, `Terminal5x7`, and `Terminal7x8`.
- Commits: `6aabd68` (`spunktsch/mod-dwarf-controller`), `32efd21` (`spunktsch/alabs-mod-custom-images`).

## Checklist
- [x] Code implemented
- [x] Emulator verification passed (5 PNG snapshots + LED check)
- [x] Pushed to fork
