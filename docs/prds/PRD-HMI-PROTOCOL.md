# PRD — Bidirectional HMI ↔ Daemon Protocol (`ax_*`)

- **Ticket:** `TICKET-003`
- **Status:** Active
- **Transport:** Null-terminated (`\0`) ASCII frames on the MOD Dwarf `webgui` UART (`/dev/ttyS*` on hardware, `tcp://127.0.0.1:9900` in `mod-hw-emulator`)
- **Coexistence:** Runs alongside the standard MOD `boot` / `r 0` handshake; all AIDA-X frames are prefixed with `ax_` so `webgui_procotol_task` dispatches them directly to `AX_handle_message()` without modifying `mod-controller-proto`.

---

## 1. Design Goals

1. **Zero UART flooding:** Rate-limit telemetry (`ax_mtr`, `ax_tun`) to ≤ 12–15 Hz and transmit only when values change.
2. **Single source of truth:** Parameter IDs in `ax_p` and `ax_sv` use the exact canonical `aidadx_core::pipeline` indices (`0..=20` legacy core + `24..=75` v1.2.0 `GATE`, `TUNER`, `DELAY`, `REVERB`).
3. **Resilient framing:** Every message is a compact, human-readable ASCII line terminated by a single `\0` byte (matching MOD Dwarf's `ringbuff_read_until(..., 0)`).

---

## 2. Controller → Daemon (Hardware Events)

| Command | Format | Description |
|---|---|---|
| **Parameter change** | `ax_p <id> <value>` | Physical knob turn or push changed canonical parameter `<id>` to `<value>` (float with up to 2 decimals). |
| **Block bypass** | `ax_b <block> <enabled>` | Block bypass toggled (`0=GATE, 1=AMP, 2=EQ, 3=CAB, 4=DELAY, 5=REVERB`, `255=GLOBAL`; `<enabled>` is `1` active / `0` bypassed). |
| **Tuner state** | `ax_t <active> <mute>` | Fullscreen chromatic tuner toggled (`A+B` chord) or mute toggled (`K1` push in tuner). |
| **Rig step** | `ax_r <delta>` | Request rig change (`-1` prev / `+1` next via `B+C` chord or rig nav). |

---

## 3. Daemon → Controller (Live State & Telemetry)

| Command | Format | Description |
|---|---|---|
| **Rig header** | `ax_rig <idx> <name>` | Updates top-bar Rig index (`1..99`) and display name (up to 16 ASCII chars). |
| **Parameter sync** | `ax_sv <id> <value>` | Syncs canonical parameter `<id>` to `<value>` on the HMI (e.g. after rig load or Web UI edit) without echoing `ax_p` back. |
| **Model input size** | `ax_ms <0\|1\|2>` | Updates dynamic conditioning slots (`PARAM1`/`PARAM2` unlocked vs. locked `---` + dimmed Knob LED). |
| **Tuner telemetry** | `ax_tun <note> <cents> <ref_hz>` | Updates fullscreen tuner note (`E2`, `A#3`, `--`), cents (`-50..+50`), and reference Hz (`440`). |
| **I/O peak meters** | `ax_mtr <in_pct> <out_pct> <clip>` | Rate-limited I/O peak bar levels (`0..100`) and clip flag (`0`/`1`; flashes `MOD` LED red on clip). |

---

## 4. Block Index → Canonical Bypass Parameter Mapping

| `<block>` | Block Name | Canonical `aidadx_core` Bypass Param | Semantics |
|---|---|---|---|
| `255` | Global | `GLOBALBYPASS` (`17`) | `enabled=1` → `0.0` (processing), `enabled=0` → `1.0` (bypassed) |
| `0` | `GATE` | `GATE_BYPASS_ID` (`24`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
| `1` | `AMP` | `NETBYPASS` (`2`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
| `2` | `EQ` | `EQBYPASS` (`3`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
| `3` | `CAB` | `CABSIMBYPASS` (`16`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
| `4` | `DELAY` | `DELAY_BYPASS_ID` (`40`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
| `5` | `REVERB` | `REVERB_BYPASS_ID` (`56`) | `enabled=1` → `0.0`, `enabled=0` → `1.0` |
