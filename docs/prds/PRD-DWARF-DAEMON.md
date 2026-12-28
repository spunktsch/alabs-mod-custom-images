# PRD — `aidadx-dwarf-daemon` (Native Rust JACK Daemon on `aidadx_core`)

- **Ticket:** `TICKET-002`
- **Status:** Active
- **Crate Location:** `daemon/` (`aidadx-dwarf-daemon`)
- **Target SoC:** MOD Dwarf Quad-Core ARM Cortex-A35 (`aarch64-unknown-linux-gnu`) + Desktop/Emulator (`x86_64-unknown-linux-gnu`)

---

## 1. Goal

Replace the generic `mod-host` + LV2 wrapper stack on the primary AIDA-X OS path with a single, self-contained **native Rust JACK daemon** built directly on `aidadx_core::pipeline`. The daemon owns:

1. **Zero-allocation real-time audio processing** via `AidaEngine::process_stereo()` inside the JACK callback (or a paced dummy audio thread for desktop/emulator development).
2. **Off-thread asset loading** via `aidadx_core::pipeline::FileLoader` (`.json`/`.aidax` neural amp models and `.wav`/`.flac` cabinet IRs with automatic sample-rate correction and prewarming).
3. **Rig persistence** on disk (`<data-dir>/rigs/*.json`, `<data-dir>/models/`, `<data-dir>/irs/`).
4. **HMI controller transport** over UART (`/dev/ttyS*`) on MOD Dwarf hardware or TCP (`tcp://127.0.0.1:9900`) against `mod-hw-emulator`.

---

## 2. Threading & Real-Time Safety Model

```text
┌─────────────────────────────┐    rtrb SPSC (wait-free)     ┌─────────────────────────────┐
│ Control / HMI Thread        │ ─── ParamCommand ──────────▶ │ Audio RT Thread (JACK/Dummy)│
│  • RigStore (JSON I/O)      │                              │  • AidaEngine::process_stereo│
│  • HmiTransport (TCP/UART)  │ ◀── Arc<EngineOutputs> ───── │  • Zero heap allocs         │
│  • TunerProcessor (MPM)     │ ◀── TunerConsumer (SPSC) ─── │  • Zero mutexes / syscalls  │
└──────────────┬──────────────┘                              └──────────────▲──────────────┘
               │ mpsc request                                               │ lock-free Handoff
               ▼                                                            │
┌─────────────────────────────┐                                             │
│ aidadx_core::FileLoader     │ ────────────────────────────────────────────┘
│  • Decode / resample / warm │
│  • Retire & free old models │
└─────────────────────────────┘
```

- **Zero allocations on the audio thread:** Parameter updates cross from the control thread via a bounded wait-free `rtrb::RingBuffer<ParamCommand>` (capacity 256). Model/IR swaps cross via `aidadx_core`'s lock-free `ModelSlot`/`CabinetSlot` handoffs.
- **Channel mapping:** Respects MOD Dwarf's `swapped_audio_channels: true` descriptor flag via `--swapped-channels` (default `true` on hardware, configurable via CLI).

---

## 3. CLI Interface

```text
aidadx-dwarf-daemon [OPTIONS]

Options:
  --hmi-addr <ADDR>      HMI transport: tcp://127.0.0.1:9900, /dev/ttyS3, or none [default: none]
  --data-dir <PATH>      Directory for rigs/, models/, irs/ [default: ./aidax-data]
  --dummy-audio          Run paced dummy audio engine (no JACK server required)
  --sample-rate <HZ>     Sample rate for dummy audio [default: 48000]
  --buffer-size <FRAMES> Buffer size for dummy audio [default: 128]
  --swapped-channels     Swap L/R hardware audio channels (MOD Dwarf hardware layout)
  --run-seconds <SECS>   Optional auto-exit timeout for automated E2E tests
```

---

## 4. Rig Persistence Format (`<data-dir>/rigs/<id>.json`)

```json
{
  "version": 1,
  "name": "California Clean",
  "model": "default",
  "cabinet": "default",
  "params": {
    "0": 0.0,
    "1": 0.0,
    "6": 1.5
  }
}
```

- `"default"` selects `aidadx_core::pipeline::FileSource::Default` (bundled `tw40_california_clean_deerinkstudios.json` and `V30-P2-audix-i5-deerinkstudios.wav`).
- Parameter keys are canonical `aidadx_core` indices (`0..=20` legacy core + `24..=75` v1.2.0 `GATE`/`TUNER`/`DELAY`/`REVERB`).

---

## 5. Verification Plan

1. `cargo test` in `daemon/`:
   - Parameter routing (`0..=20` + `24..=75`) through the wait-free `rtrb` command queue into `AidaEngine` with real stereo audio rendering.
   - Rig JSON serialization/deserialization & factory rig seeding.
   - HMI protocol framing (`boot 4 0 0 0 0 0\0` + null-delimited frame parsing).
2. Live E2E test with `mod-hw-emulator`:
   - Start `mhe-run --tcp webgui=9900 fw-dwarf.so`.
   - Start `aidadx-dwarf-daemon --dummy-audio --hmi-addr tcp://127.0.0.1:9900 --run-seconds 4`.
   - Verify `boot` handshake succeeds (`r 0` received from LPC177x firmware) and the Dwarf transitions from boot splash to the live AIDA-X AMP Main Screen.
