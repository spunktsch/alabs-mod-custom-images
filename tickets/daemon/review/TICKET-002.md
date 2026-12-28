---
id: TICKET-002
status: review
priority: critical
area: daemon
branch: daemon/ticket-002-rust-jack-daemon
created: 2026-12-28
updated: 2026-12-28
---

# Native Rust JACK Daemon (`aidadx-dwarf-daemon`) on `aidadx_core`

## Description
Create a dedicated standalone Rust daemon (`aidadx-dwarf-daemon`) that runs `aidadx_core::pipeline` directly inside a zero-allocation JACK audio callback, handles off-thread `.aidax`/`.json` neural model and `.wav`/`.flac` cabinet IR loading, persists rigs on disk, and connects to the MOD Dwarf HMI controller over UART or TCP (`tcp://127.0.0.1:9900` for `mod-hw-emulator`).

## Acceptance Criteria
- [x] Rust crate scaffolded with direct dependency on `aidadx_core` (`daemon/Cargo.toml`)
- [x] Zero-allocation JACK process callback (`--features jack`, stereo in/out with `--swapped-channels` option) + `--dummy-audio` mode for headless emulator testing
- [x] Off-thread model/IR loader (`aidadx_core::pipeline::FileLoader`) with sample-rate preparation/prewarm and lock-free swap into `AidaEngine`
- [x] Rig JSON persistence (`daemon/src/rig.rs` — load/save active rig, factory rig seeding, list `.aidax`/`.json` models & `.wav`/`.flac` IRs)
- [x] HMI transport client (`daemon/src/hmi.rs`) supporting both serial (`/dev/ttyS*`) and TCP (`--hmi-addr tcp://127.0.0.1:9900`) with automatic `boot` handshake
- [x] Unit tests (`3/3` passing) + live end-to-end test against `mod-hw-emulator --tcp webgui=19900`

## Implementation Notes
- Subsystem PRD: `docs/prds/PRD-DWARF-DAEMON.md`.
- Audio RT thread communicates with the control/HMI thread strictly through a wait-free `rtrb::RingBuffer<ParamCommand>` and `aidadx_core`'s lock-free `ModelSlot`/`CabinetSlot` handoffs + `EngineOutputs` / `TunerTap`.
- Live E2E verified: `aidadx-dwarf-daemon` loaded bundled `LSTM_12_1` model + 48 kHz 8192-frame V30 IR, connected over TCP to `mhe-run`, completed `boot 4 0 0 0 0 0` -> `r 0`, and transitioned the Dwarf to the native AIDA-X AMP screen with all 7 RGB LEDs active.

## Checklist
- [x] Feature branch created off `aidax-dwarf` (`daemon/ticket-002-rust-jack-daemon`)
- [x] PRD written (`docs/prds/PRD-DWARF-DAEMON.md`)
- [x] Code implemented (`daemon/src/{main,engine,rig,hmi,audio}.rs`)
- [x] Tests & emulator integration verified
- [x] PR created against `aidax-dwarf`
