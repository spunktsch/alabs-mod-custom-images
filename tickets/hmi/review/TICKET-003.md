---
id: TICKET-003
status: review
priority: high
area: hmi
branch: hmi/ticket-003-hmi-daemon-protocol
created: 2026-12-28
updated: 2026-12-28
---

# Bidirectional HMI ↔ Daemon Protocol (`ax_*` Commands)

## Description
Extend `mod-dwarf-controller` (`mode_aidax.c` + `main.c`) and `aidadx-dwarf-daemon` with a compact, framed, line-oriented serial protocol so physical knob turns, subpage/block changes, footswitch stomps, rig navigation, and tuner toggles sync in real time with `aidadx_core`, while the daemon streams peak meters, tuner note/cents, rig names, and dynamic `PARAM1`/`PARAM2` availability back to the 128×64 display.

## Acceptance Criteria
- [x] Protocol specification documented in `docs/prds/PRD-HMI-PROTOCOL.md`
- [x] Controller emits parameter/bypass/rig/tuner events (`ax_p`, `ax_b`, `ax_t`, `ax_r`) to `webgui` UART on user input
- [x] Controller parses incoming `ax_*` state updates (`ax_rig`, `ax_sv`, `ax_ms`, `ax_tun`, `ax_mtr`) for rig name, param sync, dynamic `PARAM1`/`PARAM2` lock state, tuner telemetry, and mini top-bar I/O meters
- [x] Rate-limited (~12 Hz, delta-only) telemetry updates that never desynchronize the LPC1778 UART link
- [x] Verified end-to-end with `aidadx-dwarf-daemon` ↔ `mod-hw-emulator --tcp webgui=19903`

## Implementation Notes
- Controller branch: `spunktsch/mod-dwarf-controller` (`hmi/ticket-003-hmi-daemon-protocol`).
- Daemon protocol module: `daemon/src/protocol.rs` (5/5 unit tests passing).
- Live E2E verified both directions: `ax_rig 1 CALIFORNIA CLEAN`, `ax_ms 1` (off-thread `LSTM_12_1` unlock), `ax_mtr 3 3 0`, `ax_p 5 2.00..3.50` -> `aidadx_core` `BASSGAIN`, `ax_b 4 1` -> `DELAY_BYPASS=0.0`, `ax_t 1 1` -> `TUNER_ACTIVE=1.0`, and `ax_tun -- 0 440` back to the Dwarf.

## Checklist
- [x] Feature branches created off `aidax-dwarf` in both repos
- [x] Protocol PRD written (`docs/prds/PRD-HMI-PROTOCOL.md`)
- [x] Controller & daemon handlers implemented
- [x] Emulator E2E test passed
- [x] PRs created against `aidax-dwarf`
