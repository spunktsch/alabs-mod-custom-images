# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Guitarists, bassists, and live/studio musicians who own a **MOD Dwarf** hardware unit and want it to boot and operate as a dedicated, standalone **AIDA-X neural amp & cabinet rig** rather than a general-purpose LV2 pedalboard host. They play on dimly lit stages, in rehearsal rooms, and at desks—frequently with hands on an instrument—and expect instant footswitch and rotary-encoder control on the Dwarf itself, paired with a familiar AIDA-X Web UI over USB or WiFi for loading models, IRs, and deep editing.

## Product Purpose

**AIDA-X OS for MOD Dwarf** is a dedicated custom firmware image for MOD Dwarf hardware, built on the open MOD OS image pipeline pioneered by **Starless by aLabs** (`sejerpz/alabs-mod-custom-images`). Instead of exposing a generic blank pedalboard canvas, the entire device—DSP runtime, on-device 128×64 HMI, RGB LED feedback, footswitch workflow, and Companion Web UI—is purposefully focused on **AIDA-X** (`aidadx_core::pipeline`): real-time neural amp captures (`.json` / `.aidax`), zero-latency two-stage partitioned FFT cabinet IR convolution (`.wav` / `.flac`), studio tone stack, noise gate, chromatic tuner, stereo delay, and vintage stereo reverb.

Success means powering on a MOD Dwarf and getting an unmistakable, zero-menu-diving AIDA-X hardware amp-head experience with full real-time audio reliability and safe reversibility back to official MOD OS or Starless.

## Positioning

Unlike stock MOD OS or Starless (which optimize for open-ended multi-plugin LV2 pedalboard routing), AIDA-X OS turns the MOD Dwarf into a **single-purpose, amp-head-first neural guitar rig** whose physical encoders, footswitches, 128×64 display, RGB LEDs, and Web UI speak one unified AIDA-X language—sharing the exact parameter contract, signal chain, model/IR compatibility, and visual identity of the AIDA-X desktop plugin and iOS app.

## Operating Context

- **On-device live & rehearsal operation (MOD Dwarf hardware):**
  - **Main SoC:** Quad-core ARM Cortex-A35 (`aarch64`, `bin-compat: aarch64-a35`) running Linux/Buildroot, JACK audio, AIDA-X DSP engine (`aidadx_core`), system control (`mod-system-control`), and the Companion Web UI server.
  - **HMI MCU:** NXP LPC177x (`mod-dwarf-controller`) communicating with the Linux SoC over three UART channels (`webgui`, `system`, `cli`) with local EEPROM state.
  - **Display:** Single **128 × 64 px 1-bit monochrome LCD** (`ST7565P`, `mono1` pixel format, PWM backlight).
  - **Physical Actuators & Feedback:**
    - `Knob 1`, `Knob 2`, `Knob 3`: 3× endless rotary encoders with push-click + 3× RGB LEDs.
    - `Footswitch A`, `Footswitch B`, `Footswitch C`: 3× footswitches + 3× RGB LEDs + two-switch chords (`A+B` Tool/Tuner, `B+C` Rig/Bank navigation).
    - `Subpage I`, `Subpage II`, `Subpage III`, `Shift`: 4× tactile panel buttons.
    - `MOD` LED: 1× status/pilot RGB LED.
  - **Audio & Connectivity:** Stereo balanced/unbalanced I/O (`swapped_audio_channels: true`), headphone output, TRS MIDI In/Out, USB-B (network/Web UI), USB-A host (MIDI / USB WiFi AP via `alabs-mod-wifi`), Control Chain.
- **Companion Web UI (Desktop / Tablet / Mobile browser):**
  - Served locally over USB networking (`192.168.51.1` / `moddwarf.local`) or WiFi AP.
  - Used for rig/preset management, uploading `.aidax`/`.json` neural models and `.wav`/`.flac` IRs, editing fine-tune parameters, and monitoring live I/O meters.
- **Emulator-first development loop (`mod-hw-emulator`):**
  - HMI firmware (`mod-dwarf-controller`) and host protocol are developed and visually verified on desktop using `mod-hw-emulator` (`mhe-run` headless snapshots + Qt5 GUI panel) before flashing real Dwarf hardware.

## Capabilities and Constraints

- **Canonical AIDA-X signal chain (`aidadx_core::pipeline`):**
  `ANTIALIASING (LPF)` → `INPUT` → `GATE` (`PRE`/`POST`/`DUAL`) → `PRE-EQ` (opt.) → `AMP` (`NETBYPASS`, `PARAM1`/`PARAM2`, SR correction) → `DCBLOCKER` (35 Hz) → `CAB` (`CABSIMBYPASS`, 2-stage partitioned FFT IR) → `POST-EQ` (default) → `OUTPUT` → Stereo FX (`DELAY` → `REVERB`, with trails) → `GLOBALBYPASS` (0.25 s click-free), flanked by Input/Output peak meters (`MeterIn`, `MeterOut`) and Chromatic `TUNER`.
- **Canonical parameter contract:**
  - Legacy core parameters (`0..=23`): `GLOBALBYPASS`, `INPUT`, `PARAM1`, `PARAM2` (dynamic via `model_input_size()`), `EQPOS`, `MTYPE`, `BASS`, `MID`, `TREBLE`, `DEPTH`, `PRESENCE`, `OUTPUT`, `NETBYPASS`, `CABSIMBYPASS`, plus Fine-Tune (`EQBYPASS`, `BFREQ`, `MFREQ`, `MIDQ`, `TFREQ`, `ANTIALIASING`, `DCBLOCKER`).
  - Extended v1.2.0 DSP & FX parameters (`24..=75`): Noise Gate (`24..=34`), Chromatic Tuner (`35..=39`), Stereo Delay (`40..=55`), Stereo Vintage Reverb (`56..=75`).
- **Format compatibility:** 100% compatible with existing AIDA-X / RTNeural `.json` and `.aidax` neural models (GRU/LSTM, stacked RNN, WaveNet `A1`/`A2`/`A2Nano`) and `.wav`/`.flac` cabinet IRs.
- **Hardware & OS safety constraints:**
  - Always preserve MOD Dwarf recovery/update mode (power-on holding `Footswitch A` + `Knob 1`) and file permissions (`fakeroot` / `asroot` in `create-image`) so users can always reflash official MOD OS or Starless.
  - Respect `aarch64-a35` CPU/memory budgets: zero-allocation audio callback, no heavy browser-side bloat on the SoC, deterministic UART/shared-memory HMI framing without desynchronizing the LPC1778 link.
  - Scope decision (initial focus): **MOD Dwarf only** (`moddwarf-new`). MOD Duo and Duo X remain upstream in Starless.
  - **SoC audio engine architecture (confirmed):** Dedicated native Rust JACK daemon built directly on `aidadx_core::pipeline` (zero-allocation JACK process callback, no `mod-host` LV2 wrapper overhead on the primary path), communicating with the LPC177x HMI controller and the Companion Web UI.

## Brand Commitments

- **Unified AIDA-X identity:** Preserve AIDA-X's unmistakable brand DNA (`AIDA DSP`, `AX` emblem, `"AI CRAFTED TONE"`, high-voltage acid-lime `#9EF902`–`#CDFF05` signature accent, tri-color `#A4F44D` / `#F4F14D` / `#F44D50` peak metering, and physical boutique amp-head hierarchy).
- **Hardware-native expression:** On the 1-bit monochrome ST7565P display, express AIDA-X's identity through crisp geometric contrast, inverted pill/header badges, and the `AX` triangle motif—while projecting AIDA-X's acid-lime and semantic colors onto the Dwarf's **7 physical RGB LEDs** and full-color **Companion Web UI**.
- **Attribution:** Clearly credit MOD Audio (open MOD OS images and hardware platform) and Andrea Del Signore / aLabs (Starless custom image builder and HMI widget foundation).

## Evidence on Hand

- Upstream AIDA-X codebase & design source of truth: `../AIDA-X/DESIGN.md`, `../AIDA-X/PRODUCT.md`, `../AIDA-X/crates/aidadx_core/src/pipeline/`.
- MOD Dwarf hardware emulation & pin/display definitions: `../mod-hw-emulator/devices/dwarf/{board.c,mod-hardware-descriptor.json}`.
- Starless image build pipeline & Dwarf HMI widget geometry: `create-image`, `build-mod-binaries`, `config.sh`, `hardware-descriptor.d/moddwarf-new/50-starless.json`.
- No fabricated latency numbers, CPU benchmarks, or commercial amp trademarks may be introduced.

## Product Principles

1. **Amp-head immediacy on hardware:** Turning on the MOD Dwarf lands directly on the live AIDA-X Rig/Amp view—primary tone controls, block bypass, tuner, and rig switching require zero menu diving.
2. **One AIDA-X mental model everywhere:** Signal-chain order (`GATE` → `AMP` → `EQ` → `CAB` → `DELAY` → `REVERB`), parameter names, units, and LED colors match AIDA-X Desktop and iOS 1:1.
3. **1-bit display clarity over visual clutter:** Every pixel on the 128×64 ST7565P LCD earns its place—legible from standing height on a dark stage, with numeric readouts and clear active/bypass states.
4. **LEDs as stage-readable telemetry:** The 7 physical RGB LEDs carry AIDA-X's color language (acid-lime active, semantic block/bypass hues, tri-color clip/tuner lock) so the guitarist reads state at a glance.
5. **Emulator-verified, brick-proof releases:** Every HMI screen and state transition is verified in `mod-hw-emulator` before hardware testing, and image builds never compromise Dwarf recovery mode.

## Accessibility & Inclusion

- Stage legibility in total darkness and harsh stage light: high-contrast 1-bit monochrome layouts (inverted headers, solid vs. outline state indicators) with adjustable PWM backlight brightness.
- Never rely on RGB LED color alone: every bypass, focus, tuner-lock, and clipping state is paired with an explicit on-screen glyph or numeric readout (`dB`, `Hz`, `ms`, `cents`, `BYP`).
- Companion Web UI follows AIDA-X accessibility standards (`44×44 pt` minimum touch targets on mobile/tablet, keyboard navigation, double-click/double-tap default reset).
