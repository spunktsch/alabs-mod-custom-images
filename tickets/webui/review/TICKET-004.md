---
id: TICKET-004
status: review
priority: medium
area: webui
branch: webui/ticket-004-companion-webui
created: 2026-12-28
updated: 2026-12-28
---

# AIDA-X Companion Web UI (USB / WiFi)

## Description
Serve the canonical AIDA-X Web UI directly from `spunktsch/AIDA-X/docs/ui-preview/` (zero UI duplication) via `aidadx-dwarf-daemon`'s embedded HTTP/1.1 + SSE server, bridged live to `aidadx_core` and the physical MOD Dwarf 128×64 HMI via `/dwarf-bridge.js`.

## Acceptance Criteria
- [x] Reuses upstream AIDA-X boutique amp-head UI directly from `--webui-dir` (photorealistic hardware plates, acid-lime triangle-mosaic baffle, cream knobs, self-hosted `.woff2` fonts — zero duplication)
- [x] Embedded HTTP/1.1 + SSE server (`daemon/src/web.rs`) with path-traversal protection and live `/dwarf-bridge.js` injection
- [x] Live REST + SSE API (`/api/state`, `/api/param`, `/api/rig/select`, `/api/rig/save`, `/api/upload/model`, `/api/upload/cabinet`, `/api/events`)
- [x] Native `<dialog closedby="any">` Save Rig modal with progressive backdrop-dismiss fallback and themed controls
- [x] 7/7 unit tests passing + 3-way live E2E verified (`HTTP API` ↔ `aidadx-dwarf-daemon` ↔ `mod-hw-emulator` 128×64 LCD)

## Implementation Notes
- Subsystem PRD: `docs/prds/PRD-COMPANION-WEBUI.md`.
- Live E2E verified: `GET /` injects `/dwarf-bridge.js`, `GET /plates/lime-triangle-baffle.png` returns `200`, `POST /api/param {"id":5,"value":4.5}` pushes `ax_sv 5 4.50` to Dwarf HMI, and `POST /api/rig/save {"name":"Brit Crunch"}` updates the emulated Dwarf LCD live to `02 BRIT CRUNCH`.

## Checklist
- [x] Feature branch created off `aidax-dwarf` (`webui/ticket-004-companion-webui`)
- [x] PRD written (`docs/prds/PRD-COMPANION-WEBUI.md`)
- [x] Embedded HTTP/SSE server & bridge implemented (`daemon/src/web.rs`, `daemon/bridge/dwarf-bridge.js`)
- [x] 3-way E2E test passed
- [x] PR created against `aidax-dwarf`
