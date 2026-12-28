# PRD — AIDA-X Companion Web UI (`TICKET-004`)

- **Ticket:** `TICKET-004`
- **Status:** Active
- **UI Source of Truth:** Directly reuses the canonical AIDA-X Web UI from `spunktsch/AIDA-X/docs/ui-preview/` (photorealistic hardware plates `amp-head-chassis.png`, `lime-triangle-baffle.png`, `knob-cream.png`, `bat-switch-*.png`, `pilot-jewel-*.png`, self-hosted `.woff2` fonts, `index.html`, `styles.css`, `app.js`) — **zero UI duplication**.
- **Served By:** `aidadx-dwarf-daemon` embedded HTTP/1.1 + SSE server (`--http-addr 0.0.0.0:8080`, `--webui-dir ../../AIDA-X/docs/ui-preview` in dev or `/usr/share/aidax/webui` on MOD Dwarf).

---

## 1. Zero-Duplication Architecture

1. `daemon/src/web.rs` serves static files directly from `--webui-dir` with strict path-traversal protection and offline-ready caching.
2. When serving `index.html`, the daemon injects `<script src="/dwarf-bridge.js"></script>` before `</body>`.
3. `daemon/bridge/dwarf-bridge.js` connects the existing AIDA-X UI DOM (`[data-knob]`, `#sw-*`, `#node-*`, `#ft-*`, `#trim-*`, `#model-file-input`, `#cab-file-input`) to the daemon's live REST + SSE API, and mounts a compact **MOD Dwarf Hardware Status & Rig Bar** (live HMI status, Rig selector, Save Rig native `<dialog>`).
4. Every parameter change from the browser updates `aidadx_core` (wait-free via `rtrb`) AND syncs `ax_sv` to the physical MOD Dwarf 128×64 HMI. Every physical knob turn on the MOD Dwarf updates `aidadx_core` AND streams live via `GET /api/events` (SSE) to connected browsers.

---

## 2. Embedded HTTP & SSE Endpoints

| Method & Path | Purpose |
|---|---|
| `GET /` | Serves `index.html` from `--webui-dir` with `<script src="/dwarf-bridge.js"></script>` injected |
| `GET /dwarf-bridge.js` | Serves the live MOD Dwarf hardware/API bridge script |
| `GET /*` | Serves static assets (`styles.css`, `app.js`, `fonts/*.woff2`, `plates/*.png`) from `--webui-dir` |
| `GET /api/state` | Returns JSON snapshot: active rig, rig list, model/IR lists, canonical params (`0..=20`, `24..=75`), `model_input_size`, `hmi_connected`, live meters |
| `POST /api/param` | Body `{"id": 5, "value": 2.5}` — updates `aidadx_core` and syncs `ax_sv` to MOD Dwarf HMI |
| `POST /api/rig/select` | Body `{"index": 0}` — loads rig from `RigStore` and syncs to `aidadx_core` + MOD Dwarf HMI |
| `POST /api/rig/save` | Body `{"name": "My Crunch"}` — persists current parameters as a new Rig JSON preset |
| `POST /api/upload/model?name=<file>` | Saves uploaded `.aidax`/`.json` model to `<data-dir>/models/` and loads off-thread |
| `POST /api/upload/cabinet?name=<file>` | Saves uploaded `.wav`/`.flac` cabinet IR to `<data-dir>/irs/` and loads off-thread |
| `GET /api/events` | Server-Sent Events (`text/event-stream`) streaming live parameter updates, rig switches, and I/O meters |
