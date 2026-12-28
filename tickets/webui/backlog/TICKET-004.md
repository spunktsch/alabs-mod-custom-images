---
id: TICKET-004
status: backlog
priority: medium
area: webui
branch: feat/ticket-004-companion-webui
created: 2026-12-28
updated: 2026-12-28
---

# AIDA-X Companion Web UI (USB / WiFi)

## Description
Build and serve the AIDA-X Companion Web UI directly from `aidadx-dwarf-daemon` over HTTP/WebSocket, matching `DESIGN.md` ("The Acid-Lime Boutique Head") for desktop, tablet, and mobile browsers.

## Acceptance Criteria
- [ ] Boutique amp-head layout (acid-lime triangle-mosaic baffle, bronze faceplate, cream knobs, 6-pill signal-chain strip, 60 fps I/O meters)
- [ ] Live WebSocket sync with `aidadx-dwarf-daemon` and physical Dwarf HMI
- [ ] Rig manager (create, rename, save, switch) and file uploader for `.aidax`/`.json` models and `.wav`/`.flac` cabinet IRs
- [ ] Zero-scroll mobile portrait `AMP` view with `44×44 pt` minimum touch targets
- [ ] Audited with `impeccable` skill (`critique` / `audit` / `polish`)

## Checklist
- [ ] Feature branch created off `aidax-dwarf`
- [ ] UI built & wired to daemon WebSocket API
- [ ] Impeccable audit passed
- [ ] PR created against `aidax-dwarf`
