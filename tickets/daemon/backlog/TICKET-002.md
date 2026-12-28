---
id: TICKET-002
status: backlog
priority: critical
area: daemon
branch: feat/ticket-002-rust-jack-daemon
created: 2026-12-28
updated: 2026-12-28
---

# Native Rust JACK Daemon (`aidadx-dwarf-daemon`) on `aidadx_core`

## Description
Create a dedicated standalone Rust daemon (`aidadx-dwarf-daemon`) that runs `aidadx_core::pipeline` directly inside a zero-allocation JACK audio callback, handles off-thread `.aidax`/`.json` neural model and `.wav`/`.flac` cabinet IR loading, persists rigs on disk, and connects to the MOD Dwarf HMI controller over UART or TCP (`tcp://127.0.0.1:9900` for `mod-hw-emulator`).

## Acceptance Criteria
- [ ] Rust crate scaffolded with direct dependency on `aidadx_core`
- [ ] Zero-allocation JACK process callback (stereo in/out with `swapped_audio_channels` option) + optional `--dummy-audio` mode for headless emulator testing
- [ ] Off-thread model/IR loader with `prepare_sample_rate()` / `prewarm()` and lock-free swap into the audio engine
- [ ] Rig JSON persistence (load/save active rig, list factory & user models/IRs)
- [ ] HMI transport client supporting both serial (`/dev/ttyS*`) and TCP (`--hmi-addr tcp://127.0.0.1:9900`) with automatic `boot` handshake
- [ ] Unit tests + live end-to-end test against `mod-hw-emulator --tcp webgui=9900`

## Implementation Notes
- Reference `../AIDA-X/crates/aidadx_core/src/pipeline/` for canonical parameter indices `0..=75`, `EngineOutputs`, and `MeterBallistics`.
- Keep cross-compilation to `aarch64-unknown-linux-gnu` clean (avoid desktop GUI dependencies).

## Checklist
- [ ] Feature branch created off `aidax-dwarf`
- [ ] PRD / protocol spec written if needed
- [ ] Code implemented
- [ ] Tests & emulator integration verified
- [ ] PR created against `aidax-dwarf`
