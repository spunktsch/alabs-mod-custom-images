# AIDA-X OS for MOD Dwarf — Agent & Workflow Guide

Dedicated firmware and custom image builder for running **AIDA-X** natively on **MOD Dwarf** hardware, with a purpose-built AIDA-X HMI (128×64 monochrome LCD + 7 RGB LEDs + physical knobs/footswitches) and AIDA-X Companion Web UI.

Built on the open MOD OS image pipeline pioneered by **Starless by aLabs** (`sejerpz/alabs-mod-custom-images`).

---

## 1. Mission & Scope

- **Target hardware:** **MOD Dwarf only** (`moddwarf-new`, `aarch64-a35`). Do not break upstream MOD Duo / Duo X scripts unnecessarily, but all new features, HMI screens, and UX decisions target MOD Dwarf first.
- **Core goal:** Turn the MOD Dwarf into a dedicated **AIDA-X neural amp & cabinet rig** whose on-device HMI and Companion Web UI mirror the AIDA-X mental model, signal chain, and visual identity—replacing generic MOD pedalboard editing on the primary path.
- **Source of truth documents:**
  - `PRODUCT.md` — Product truth, users, capabilities, constraints, and principles.
  - `DESIGN.md` — Canonical visual & hardware HMI design system (128×64 `mono1` LCD, 7 RGB LEDs, Companion Web UI tokens).
  - Sibling repositories (when mounted alongside this repo):
    - `../AIDA-X` — Upstream Rust DSP engine (`aidadx_core`), canonical 0..=75 parameter contract, and desktop/iOS UI design system.
    - `../mod-hw-emulator` — Desktop emulator for the real MOD Dwarf LPC177x HMI firmware (`mhe-run` headless CLI + Qt5 panel GUI).

---

## 2. Target Hardware Reference (MOD Dwarf)

Always design and code within the real hardware limits:

| Subsystem | Specification |
|---|---|
| **Main SoC** | Quad-core ARM Cortex-A35 (`aarch64`, `bin-compat: aarch64-a35`), Linux / Buildroot, JACK audio |
| **HMI Controller MCU** | NXP LPC177x (`mod-dwarf-controller`), connected via 3 UARTs (`webgui`, `system`, `cli`) + local EEPROM |
| **Display** | Single **128 × 64 px**, 1-bit monochrome (`ST7565P`, `mono1` pixel format), PWM backlight |
| **Rotary Encoders** | 3× endless encoders with push-click (`Knob 1`, `Knob 2`, `Knob 3`) + 3× RGB LEDs |
| **Footswitches** | 3× footswitches (`Footswitch A`, `Footswitch B`, `Footswitch C`) + 3× RGB LEDs + chords (`A+B`, `B+C`) |
| **Panel Buttons** | 4× tactile buttons (`Subpage I`, `Subpage II`, `Subpage III`, `Shift`) |
| **Status LED** | 1× `MOD` RGB pilot LED |
| **Audio / I/O** | Stereo In/Out (`swapped_audio_channels: true`), Headphone out, TRS MIDI In/Out, USB-B (network/Web UI), USB-A host (MIDI / USB WiFi AP via `alabs-mod-wifi`), Control Chain |

---

## 3. Repository Structure

```text
alabs-mod-custom-images/          # Branch: aidax-dwarf
├── AGENTS.md                     # This file — agent & engineering guide
├── README.md                     # Project overview, hardware map, build & flash guide
├── PRODUCT.md                    # Impeccable product truth (schema v1)
├── DESIGN.md                     # Impeccable design system (128×64 HMI + RGB LEDs + Web UI)
├── .impeccable/                  # Impeccable configuration & design artifacts
│   └── config.json
├── .agents/skills/impeccable/    # Installed impeccable design skill (workspace-local)
├── config.sh                     # Image build configuration
├── create-image                  # Packs custom .tar firmware image from official MOD base image
├── build-mod-binaries            # Cross-compiles host/system binaries inside Docker build env
├── docker-build                  # Runs build-mod-binaries inside the MOD platform Docker container
├── hardware-descriptor.d/
│   └── moddwarf-new/             # Dwarf hardware descriptor & HMI widget area drop-ins
├── rootfs.d/                     # Platform rootfs overlays copied into the target image
├── mod-dwarf-controller/         # Submodule: LPC177x HMI controller firmware
├── mod-system-control/           # Submodule: System control daemon & /sys_msgs bridge
├── mod-ui/                       # Submodule: Web server & HMI serial bridge
├── mod-host/                     # Submodule: LV2/JACK host
└── alabs-mod-diagnostics-logs/   # Submodule: Anonymized diagnostics export
```

---

## 4. Engineering Invariants & Safety Rules

### 4.1 Brick-Proof Image Building (`create-image`)
- **Always preserve `fakeroot` / `asroot` ownership:** Every write into `$BASE_SYSTEM_DIR` during image assembly must go through `asroot` (`fakeroot -i ... -s ...`). Writing directly leaves host-user-owned files in the rootfs and breaks setuid/system utilities like `/sbin/reboot` (which breaks on-device upgrade mode).
- **Never break recovery / update mode:** Holding `Footswitch A` + `Knob 1` at power-on must always boot the Dwarf into USB mass-storage update mode so any user can revert to official MOD OS or Starless.
- **Deterministic versioning:** Follow clear monotone custom version tags (e.g. `v{base-mod-version}-aidax{N}`) so builds and `mod-hw-emulator` EEPROM states stay isolated.

### 4.2 Real-Time Audio & AIDA-X Core Compatibility
- **Native Rust JACK daemon (`aidadx_core` directly):** The primary audio engine on the Cortex-A35 is a dedicated native Rust JACK daemon built directly on `aidadx_core::pipeline` (no `mod-host` LV2 wrapper overhead on the primary path), bridging directly to the LPC177x HMI controller and the Companion Web UI.
- **Zero-allocation audio path:** Audio processing on the Cortex-A35 must never allocate memory, take blocking locks, or perform filesystem I/O inside the JACK process callback. Model (`.json`/`.aidax`) and cabinet IR (`.wav`/`.flac`) loading and sample-rate prewarming happen off-thread.
- **Canonical parameter contract:** Do not duplicate or drift parameter ranges, defaults, units, or enum labels away from `AIDA-X/crates/aidadx_core/src/pipeline/params.rs` (`0..=23` legacy core + `24..=75` v1.2.0 `GATE`, `TUNER`, `DELAY`, `REVERB`).
- **Backward compatibility:** Existing `.json`/`.aidax` neural models and `.wav`/`.flac` IRs must load identically to AIDA-X desktop/iOS.

### 4.3 HMI Protocol & 128×64 Display Craft
- **Framed, resilient serial/SHM transport:** Never flood the LPC1778 UART or `/sys_msgs` shared memory with unframed bursts (which can desynchronize the MCU link). Batch or rate-limit display redraws cleanly.
- **Follow `DESIGN.md` strictly:** Every HMI layout, font size, LED color mapping, and Companion Web UI component must obey `DESIGN.md` and `PRODUCT.md`.
- **Use the `impeccable` skill:** Whenever designing, shaping, auditing, or polishing the Companion Web UI or HMI visual specifications, load and follow `.agents/skills/impeccable/SKILL.md` (already installed in this workspace).

---

## 5. Development & Verification Workflow

### 5.1 Emulator-First HMI Testing (`mod-hw-emulator`)
Always verify HMI firmware changes in `../mod-hw-emulator` before touching real hardware:

```bash
# Build Dwarf firmware module & headless runner
make -C ../mod-hw-emulator FW_DWARF="$(pwd)/mod-dwarf-controller"

# Headless smoke test + PNG screen capture
../mod-hw-emulator/build/mhe-run ../mod-hw-emulator/build/fw-dwarf.so \
  "wait 1000" "send webgui boot 4 0 0 0 0 0" "wait 3000" "snap screen.png" leds

# Interactive Qt5 panel GUI with TCP webgui bridge
make -C ../mod-hw-emulator gui
../mod-hw-emulator/build/mod-hw-emulator --tcp webgui=9900 ../mod-hw-emulator/build/fw-dwarf.so
```

### 5.2 Building a MOD Dwarf Image
```bash
# 1. Update submodules & dependencies
./create-image moddwarf-new update

# 2. Build custom image from an official MOD Dwarf base .tar
./create-image moddwarf-new build images/templates/moddwarf-<version>.tar aidax1
```

---

## 6. Git, Ticket & PRD Workflow (Mandatory)

Every non-trivial task MUST follow this workflow without exception:

### 6.1 Always Work in Feature Branches
- **Never commit feature or fix work directly to `aidax-dwarf` or `main`.**
- Keep `main` clean to track upstream `sejerpz/alabs-mod-custom-images`.
- Keep `aidax-dwarf` as the integration branch for AIDA-X OS on MOD Dwarf.
- Always branch off `aidax-dwarf` (both in this repo and in `spunktsch/mod-dwarf-controller`) using:
  - `feat/ticket-NNN-<short-topic>`
  - `fix/ticket-NNN-<short-topic>`
  - `hmi/ticket-NNN-<short-topic>`
  - `daemon/ticket-NNN-<short-topic>`
  - `webui/ticket-NNN-<short-topic>`
- Open a Pull Request against `aidax-dwarf` (`gh pr create --base aidax-dwarf ...`) when ready.

### 6.2 Always Track Work with Tickets & PRDs
- **Master PRD:** `docs/PRD.md` (with detailed subsystem PRDs in `docs/prds/PRD-<TOPIC>.md` for new protocols, daemons, or major HMI/UI features).
- **Ticket Pipeline (`tickets/`):**
  ```text
  tickets/
  ├── _meta.json              # Highest ticket ID counter
  ├── hmi/{backlog,active,review,done}/TICKET-NNN.md
  ├── daemon/{backlog,active,review,done}/TICKET-NNN.md
  ├── webui/{backlog,active,review,done}/TICKET-NNN.md
  ├── image/{backlog,active,review,done}/TICKET-NNN.md
  └── misc/{backlog,active,review,done}/TICKET-NNN.md
  ```
- **Lifecycle:**
  1. Create or pick a ticket (`tickets/<area>/backlog/TICKET-NNN.md`) and bump `ticket_counter` in `tickets/_meta.json`.
  2. Move the ticket to `active/` (and set YAML `status: active`) when starting work on the feature branch.
  3. Update acceptance criteria & checklist items incrementally while implementing.
  4. Move the ticket to `review/` (and `status: review`) when opening the PR, and to `done/` once merged.

### 6.3 Commits & Submodules
- **Commit messages:** `TICKET-NNN: <type>(<scope>): <summary>` (e.g. `TICKET-002: feat(daemon): scaffold aidadx-dwarf-daemon on aidadx_core`).
- **Keep submodules clean:** When modifying `mod-dwarf-controller` (or other submodules), work on a matching feature branch in the fork (`spunktsch/mod-dwarf-controller`) before pinning the commit in this repo.
- **No AI author attribution in commits:** Follow upstream convention—human maintainer reviews and owns every commit.
