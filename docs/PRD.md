# AIDA-X OS for MOD Dwarf — Master Product Requirements Document (PRD)

- **Status:** Active
- **Target Hardware:** MOD Dwarf (`aarch64-a35` SoC + NXP `LPC177x` HMI MCU, `128×64` ST7565P `mono1` LCD, 7 RGB LEDs, 3 push-encoders, 3 footswitches, 4 panel buttons)
- **Primary Branch:** `aidax-dwarf` (`spunktsch/alabs-mod-custom-images`)
- **Controller Fork:** `spunktsch/mod-dwarf-controller` (`aidax-dwarf`)
- **Upstream DSP Core:** `spunktsch/AIDA-X` (`crates/aidadx_core`)

---

## 1. Executive Summary

**AIDA-X OS for MOD Dwarf** turns the MOD Dwarf hardware into a dedicated, standalone **AIDA-X neural guitar amp & cabinet rig**. Instead of booting into a general-purpose LV2 pedalboard host, the Dwarf boots directly into AIDA-X with:

1. **Native Rust JACK Daemon (`aidadx-dwarf-daemon`)** built directly on `aidadx_core::pipeline` (zero-allocation JACK process callback, no `mod-host` LV2 wrapper overhead).
2. **Purpose-Built 128×64 AIDA-X HMI** on the NXP LPC177x controller (`spunktsch/mod-dwarf-controller`) mirroring AIDA-X's signal chain (`GATE` → `AMP` → `EQ` → `CAB` → `DELAY` → `REVERB` + `TUNER`), physical amp-head ergonomics, and 7-LED RGB telemetry.
3. **AIDA-X Companion Web UI** served directly by the Dwarf over USB networking (`192.168.51.1` / `moddwarf.local`) or WiFi AP (`alabs-mod-wifi`) for Rig/Model/IR management, file uploads, and live editing.
4. **Brick-Proof Image Pipeline** (`create-image moddwarf-new`) preserving `fakeroot` ownership and MOD Dwarf USB recovery/update mode (`Footswitch A` + `Knob 1` at power-on).

---

## 2. System Architecture

```text
┌───────────────────────────────────────────────────────────────────────────┐
│ MOD Dwarf SoC (Quad Cortex-A35, Linux/Buildroot, JACK)                    │
│                                                                           │
│  ┌─────────────────────────────────────────────────────────────────────┐  │
│  │ aidadx-dwarf-daemon (Rust)                                          │  │
│  │  • JACK Audio RT Callback ──▶ aidadx_core::pipeline (0-alloc)       │  │
│  │  • Off-thread Model/IR Loader (.aidax/.json, .wav/.flac, prewarm)   │  │
│  │  • Rig & State Persistence (/data/aidax/rigs, models, irs)          │  │
│  │  • HMI Serial/TCP Bridge ◀──▶ /dev/ttyS* (or tcp://127.0.0.1:9900)  │  │
│  │  • Companion Web UI + WebSocket Server (HTTP :80)                   │  │
│  └─────────────────────────────────────────────────────────────────────┘  │
└───────────────────────────────────▲───────────────────────────────────────┘
                                    │ UART (webgui / system)
                                    ▼
┌───────────────────────────────────────────────────────────────────────────┐
│ MOD Dwarf HMI MCU (NXP LPC177x, FreeRTOS — spunktsch/mod-dwarf-controller)│
│  • mode_aidax.c: Boot Splash, AMP/Block Views, Signal Chain, Tuner,       │
│                  Model/IR Browser, 7 RGB LEDs                             │
│  • Verified on Desktop via mod-hw-emulator (mhe-run + Qt5 GUI)            │
└───────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Canonical DSP & Parameter Contract

Every parameter index, range, default, unit, and conditional visibility rule (`PARAM1`/`PARAM2` via `model_input_size()`) is sourced directly from `AIDA-X/crates/aidadx_core/src/pipeline/params.rs`:

- **Legacy Core (`0..=23`):** `GLOBALBYPASS`, `INPUT`, `PARAM1`, `PARAM2`, `EQPOS`, `MTYPE`, `BASS`, `MID`, `TREBLE`, `DEPTH`, `PRESENCE`, `OUTPUT`, `NETBYPASS`, `CABSIMBYPASS`, `EQBYPASS`, `BFREQ`, `MFREQ`, `MIDQ`, `TFREQ`, `ANTIALIASING`, `DCBLOCKER`.
- **v1.2.0 Extended FX (`24..=75`):**
  - `GATE` (`24..=34`)
  - `TUNER` (`35..=39`)
  - `DELAY` (`40..=55`)
  - `REVERB` (`56..=75`)

---

## 4. Milestones & Ticket Roadmap

| Milestone | Tickets | Goal |
|---|---|---|
| **M1 — Foundation & Native HMI Prototype** | `TICKET-001` (Done) | Fork `mod-dwarf-controller`, establish `DESIGN.md`/`PRODUCT.md`, build & verify first 5 native 128×64 AIDA-X HMI screens in `mod-hw-emulator`. |
| **M2 — Native Rust JACK Daemon** | `TICKET-002` | Create `aidadx-dwarf-daemon` directly on `aidadx_core` with JACK audio, off-thread `.aidax`/`.json` & `.wav`/`.flac` loading, rig persistence, and `tcp://` + UART HMI bridge. |
| **M3 — Live Bidirectional HMI ↔ Daemon Protocol** | `TICKET-003` | Define & implement compact framed `ax_*` serial commands for live parameter sync, 60 fps peak meters, chromatic tuner note/cents, and inline Model/IR browsing. |
| **M4 — AIDA-X Companion Web UI** | `TICKET-004` | Serve AIDA-X boutique amp-head Web UI over USB/WiFi with live WebSocket telemetry, Rig manager, and Model/IR uploads. |
| **M5 — MOD Dwarf Firmware Image (`create-image`)** | `TICKET-005` | Cross-compile `aidadx-dwarf-daemon` for `aarch64-a35`, add systemd service & rootfs overlay, pack & verify flashable `moddwarf-…-aidax1.tar`. |

---

## 5. Non-Functional Requirements & Guardrails

- **Real-time audio safety:** Zero heap allocations, zero blocking mutexes, zero filesystem I/O in the JACK audio callback.
- **Brick-proof recovery:** Never break `Footswitch A` + `Knob 1` USB update mode or `fakeroot` permissions in `create-image`.
- **Emulator-first verification:** Every HMI screen and protocol command must be tested in `mod-hw-emulator` before hardware deployment.
- **Git hygiene:** Every change lives on a dedicated feature branch off `aidax-dwarf`, backed by a ticket in `tickets/` and/or a focused PRD in `docs/prds/`.
