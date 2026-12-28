# AIDA-X OS for MOD Dwarf

A dedicated custom firmware image for **MOD Dwarf** hardware that turns the device into a standalone **AIDA-X neural guitar amp & cabinet rig**—featuring a purpose-built **AIDA-X HMI** on the Dwarf's 128×64 display, RGB LED telemetry, hardware amp-head controls, and an **AIDA-X Companion Web UI**.

Built on the open MOD OS custom-image architecture created by **Starless by aLabs** ([`sejerpz/alabs-mod-custom-images`](https://github.com/sejerpz/alabs-mod-custom-images)) and **MOD Audio**.

> **Status:** Early development on branch `aidax-dwarf`. Architecture, product spec, and design system are in place; HMI firmware and SoC integration are actively being built.

---

## Vision: AIDA-X First, Built for MOD Dwarf Hardware

Stock MOD OS and Starless are fantastic general-purpose LV2 pedalboard hosts. **AIDA-X OS** takes a different path: it dedicates the entire MOD Dwarf hardware experience to the **AIDA-X** signal chain (`aidadx_core`):

```text
INPUT ─▶ GATE ─▶ [PRE-EQ] ─▶ NEURAL AMP (.aidax/.json) ─▶ CAB IR (.wav/.flac) ─▶ [POST-EQ] ─▶ OUTPUT ─▶ DELAY ─▶ REVERB
                                                                                                   ▲
                                                                                           CHROMATIC TUNER
```

### Key Highlights
- **Boot directly into AIDA-X:** No blank pedalboard setup—power on the Dwarf and start playing immediately.
- **100% AIDA-X HMI on the 128×64 LCD:** Clean 1-bit pixel layout aligned to the Dwarf's 3 push-encoders, 3 subpage buttons (`I` / `II` / `III`), `Shift` block selector, and 3 footswitches (`A` / `B` / `C`), plus fullscreen chromatic tuner and inline `.aidax`/`.json` & `.wav`/`.flac` browser.
- **Stage-Readable RGB LED Telemetry:** AIDA-X's signature acid-lime (`#9ef902`) and semantic block colors mapped onto the Dwarf's 7 physical RGB LEDs (`MOD` pilot, `Knob 1–3`, `Footswitch A–C`).
- **AIDA-X Companion Web UI:** Manage rigs, upload neural captures and cabinet IRs, and tweak fine-tune parameters over USB or WiFi AP (`alabs-mod-wifi`) using the familiar AIDA-X boutique amp-head interface.
- **Safe & Reversible:** Installed via the standard MOD Dwarf manual update procedure—you can revert to official MOD OS or Starless at any time.

---

## Hardware Control Overview

| Control | Function |
|---|---|
| **Knob 1 / 2 / 3 (Turn)** | Adjust the 3 parameters on the active block & subpage (default `AMP` Subpage I: `INPUT`, `PARAM1`, `OUTPUT`) |
| **Knob 1 / 2 / 3 (Push)** | Toggle boolean/enum or open inline Model / IR picker (Shift+Push resets to default) |
| **Subpage I / II / III** | Switch parameter pages within the focused AIDA-X block (e.g. `AMP`: Front Plate / Tone Core / Power & Model) |
| **Shift** | Open AIDA-X Signal-Chain Block Selector (`GATE`, `AMP`, `EQ`, `CAB`, `DELAY`, `REVERB`, `FINE-TUNE`) / long-press for System & WiFi settings |
| **Footswitch A / B / C** | Per-rig assignable stomp actions (default: Global Bypass / Delay / Reverb) |
| **Chord A + B** | Toggle fullscreen **Chromatic Tuner** |
| **Chord B + C** | **Rig / Bank Navigation** (Prev / Next Rig) |

For full screen layouts, LED color rules, and Companion Web UI tokens, see [`DESIGN.md`](DESIGN.md) and [`PRODUCT.md`](PRODUCT.md).

---

## Architecture

- **Main SoC (`aarch64-a35`, Linux/Buildroot):** Runs JACK audio with a dedicated **native Rust JACK daemon built directly on `aidadx_core`** (zero-allocation audio callback, no `mod-host` LV2 wrapper overhead), alongside `mod-system-control`, WiFi AP (`alabs-mod-wifi`), and the AIDA-X Companion Web UI.
- **HMI Controller (`NXP LPC177x`):** Custom `mod-dwarf-controller` firmware (forked at [`spunktsch/mod-dwarf-controller`](https://github.com/spunktsch/mod-dwarf-controller), branch `aidax-dwarf`) driving the `128×64` ST7565P `mono1` LCD, encoders, buttons, footswitches, and 7 RGB LEDs over the `webgui` / `system` / `cli` UART channels.
- **Desktop Emulation:** Developed and visually verified using [`mod-hw-emulator`](https://github.com/spunktsch/mod-hw-emulator) (`mhe-run` headless snapshots + Qt5 Dwarf panel GUI) before flashing physical hardware.

---

## Documentation & Agent Setup

- [`PRODUCT.md`](PRODUCT.md) — Product vision, target hardware context, signal chain, and constraints.
- [`DESIGN.md`](DESIGN.md) — Unified AIDA-X design system for the 128×64 HMI, RGB LEDs, and Companion Web UI.
- [`AGENTS.md`](AGENTS.md) — Engineering invariants, emulator workflow, image build rules, and git conventions.
- [`.agents/skills/impeccable/`](.agents/skills/impeccable/SKILL.md) — Installed `impeccable` design skill for UI/HMI design, auditing, and refinement.

---

## Building the Image

The image builder patches an official MOD Dwarf base image using `fakeroot` and Docker:

```bash
# Initialize / update submodules
./create-image moddwarf-new update

# Build an AIDA-X OS image from an official MOD Dwarf base tar
./create-image moddwarf-new build images/templates/moddwarf-<base-version>.tar aidax1
```

### Versioning Convention

```text
v{base-mod-image-version}-aidax{version-number}
```

Example: `v1.14.0.3370-aidax1`

---

## Installation & Reverting

1. Follow the [Official MOD Releases Guide](https://wiki.mod.audio/wiki/Releases) for the **manual update procedure**.
2. Boot the MOD Dwarf into **update mode** (power on while holding `Footswitch A` + `Knob 1` for 5 seconds).
3. Copy the generated `moddwarf-…-aidax….tar` image to the mounted USB volume and eject safely.
4. **To revert:** Repeat the update procedure with an official MOD OS image or a [Starless release](https://github.com/sejerpz/alabs-mod-custom-images/releases).

---

## Credits

- **[MOD Audio](https://mod.audio/)** for the MOD Dwarf hardware and open MOD OS images.
- **[Andrea Del Signore / aLabs (Starless)](https://github.com/sejerpz/alabs-mod-custom-images)** for the custom image builder, HMI widgets, WiFi AP, and `mod-hw-emulator` ecosystem.
- **[AIDA-X](https://github.com/spunktsch/AIDA-X)** for the neural amp modeling engine, DSP pipeline, and visual design system.
