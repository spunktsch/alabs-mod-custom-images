---
id: TICKET-003
status: backlog
priority: high
area: hmi
branch: feat/ticket-003-hmi-daemon-protocol
created: 2026-12-28
updated: 2026-12-28
---

# Bidirectional HMI ↔ Daemon Protocol (`ax_*` Commands)

## Description
Extend `mod-dwarf-controller` (`mode_aidax.c` + `protocol.c`) and `aidadx-dwarf-daemon` with a compact, framed, line-oriented serial protocol so physical knob turns, subpage/block changes, footswitch stomps, rig navigation (`B+C` chord), and inline Model/IR browsing sync in real time with `aidadx_core`, while the daemon streams peak meters, tuner note/cents, and dynamic `PARAM1`/`PARAM2` availability back to the 128×64 display.

## Acceptance Criteria
- [ ] Protocol specification documented in `docs/prds/PRD-HMI-PROTOCOL.md`
- [ ] Controller emits parameter/bypass/rig/tuner events to `webgui` UART on user input
- [ ] Controller parses incoming `ax_*` state updates (rig name, param values, `PARAM1`/`PARAM2` lock state, tuner note & cents, I/O meters, model/IR list entries)
- [ ] Rate-limited display/meter redraws that never desynchronize the LPC1778 UART link
- [ ] Verified end-to-end with `aidadx-dwarf-daemon` ↔ `mod-hw-emulator --tcp webgui=9900`

## Checklist
- [ ] Feature branch created off `aidax-dwarf`
- [ ] Protocol PRD written (`docs/prds/PRD-HMI-PROTOCOL.md`)
- [ ] Controller & daemon handlers implemented
- [ ] Emulator E2E test passed
- [ ] PR created against `aidax-dwarf`
