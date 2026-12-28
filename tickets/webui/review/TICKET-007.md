---
id: TICKET-007
title: Update Dwarf Companion Web UI to latest AIDA-X 4K woven-baffle design & 6-block live sync
area: webui
status: review
branch: webui/ticket-007-sync-latest-aidax-ui
---

# TICKET-007: Update Dwarf Companion Web UI to latest AIDA-X 4K design & 6-block live sync

## Summary
- [x] Sync Companion Web UI in `webui/` to latest `spunktsch/AIDA-X` (`4a5d3bc`) visuals: 4K neon woven-baffle amp head (`amp-head-chassis.png`), embroidered `AX` patch (`ax-baffle-patch.png`), 9×9 knob sprites (`knob-cream-strip.png`), and matte-black CNC neon LED mini rocker switches (`bat-switch-up/down.png`).
- [x] Upgrade Signal-Chain Strip to all 6 blocks (`GATE`, `NEURAL AMP`, `TONE EQ`, `CAB IR`, `DELAY`, `REVERB`) + tabbed bottom bar (`FINE-TUNE | GATE | DELAY | REVERB`).
- [x] Upgrade `daemon/bridge/dwarf-bridge.js` & `webui/app.js` (`window.__aidaxUI`) for full bidirectional parameter sync (`0..=20`, `24..=34`, `40..=55`, `56..=75`) and real-time IN/OUT peak metering from Dwarf SSE (`/api/events`).
- [x] Prefer `$ALABS_ROOT/webui` in `create-image`.
- [x] Hot-deployed and verified live on MOD Dwarf (`http://192.168.51.1/`).
