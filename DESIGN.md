---
name: AIDA-X MOD Dwarf
description: Dedicated AIDA-X neural amp-head firmware and HMI design system for MOD Dwarf hardware (128x64 ST7565P mono1 LCD + 7 RGB hardware LEDs + Companion Web UI)
colors:
  acid-lime: "#9ef902"
  acid-lime-bright: "#cdff05"
  acid-lime-deep: "#8bf700"
  baffle-lime-ground: "#a8e806"
  baffle-ink: "#162406"
  meter-green: "#a4f44d"
  meter-yellow: "#f4f14d"
  meter-red: "#f44d50"
  stage-obsidian: "#121210"
  header-charcoal: "#222220"
  footer-charcoal: "#171716"
  bar-border: "#33322e"
  slot-recess: "#181816"
  slot-border: "#3a3934"
  pill-surface: "#1f201d"
  pill-border: "#3e3f39"
  pill-active-olive: "#2a3911"
  faceplate-bronze-dark: "#1c170c"
  faceplate-bronze-warm: "#2a220f"
  knob-cream: "#e5dfd0"
  knob-cream-shadow: "#beb7a3"
  knob-locked: "#7e7a70"
  silkscreen-ivory: "#dbd8ce"
  silkscreen-brass: "#cfc7b2"
  silkscreen-muted: "#a6a59c"
  lcd-pixel-on: "#e8f2d8"
  lcd-pixel-off: "#141a10"
  led-amp-lime: "#9ef902"
  led-bypass-dim: "#2a2e26"
  led-gate-cyan: "#38d9c0"
  led-eq-amber: "#f4c84d"
  led-delay-sky: "#4da8f4"
  led-reverb-violet: "#b37cf4"
  led-tuner-lock: "#a4f44d"
  led-clip-red: "#f44d50"
typography:
  display:
    fontFamily: "Lexend, SF Pro Display, system-ui, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 700
    lineHeight: 1.0
    letterSpacing: "0.03em"
  headline:
    fontFamily: "Public Sans, SF Pro Display, system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: "0.14em"
  title:
    fontFamily: "Public Sans, Barlow Condensed, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "0.08em"
  body:
    fontFamily: "Public Sans, system-ui, -apple-system, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.35
    letterSpacing: "0em"
  label:
    fontFamily: "Public Sans, Barlow Condensed, system-ui, sans-serif"
    fontSize: "0.6875rem"
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: "0.05em"
  mono:
    fontFamily: "JetBrains Mono, SF Mono, ui-monospace, Menlo, Consolas, monospace"
    fontSize: "0.6875rem"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "0em"
  hmi-header:
    fontFamily: "AIDA-X 5x7 Bitmap Mono"
    fontSize: "7px"
    fontWeight: 700
    lineHeight: 1.14
    letterSpacing: "1px"
  hmi-value:
    fontFamily: "AIDA-X 6x10 Bitmap Mono"
    fontSize: "10px"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "1px"
  hmi-micro:
    fontFamily: "AIDA-X 4x6 Bitmap Mono"
    fontSize: "6px"
    fontWeight: 400
    lineHeight: 1.16
    letterSpacing: "1px"
rounded:
  xxs: "2px"
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "10px"
  pill: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
components:
  hmi-top-bar:
    backgroundColor: "{colors.lcd-pixel-on}"
    textColor: "{colors.lcd-pixel-off}"
    typography: "{typography.hmi-header}"
    height: "10px"
    width: "128px"
  hmi-encoder-cell:
    backgroundColor: "{colors.lcd-pixel-off}"
    textColor: "{colors.lcd-pixel-on}"
    typography: "{typography.hmi-value}"
    height: "37px"
    width: "40px"
  hmi-footer-slot:
    backgroundColor: "{colors.lcd-pixel-off}"
    textColor: "{colors.lcd-pixel-on}"
    typography: "{typography.hmi-micro}"
    height: "10px"
    width: "42px"
  web-chain-node-active:
    backgroundColor: "{colors.pill-active-olive}"
    textColor: "{colors.silkscreen-ivory}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "8px 12px"
  web-chain-node-bypassed:
    backgroundColor: "{colors.footer-charcoal}"
    textColor: "{colors.silkscreen-muted}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "8px 12px"
  web-meter-pill:
    backgroundColor: "{colors.pill-surface}"
    textColor: "{colors.silkscreen-ivory}"
    typography: "{typography.mono}"
    rounded: "{rounded.sm}"
    padding: "8px 12px"
---

# Design System: AIDA-X MOD Dwarf

<!-- SEED: established before firmware HMI & Web UI implementation; run /impeccable document once HMI widgets and Web UI code exist to capture final tokens and sidecar snippets. -->

## Overview

**Creative North Star: "The Acid-Lime Boutique Head — Cast in Aluminum & 1-Bit Pixels"**

AIDA-X OS transforms the MOD Dwarf from a generic pedalboard box into a dedicated physical neural guitar amp head. It inherits the exact visual soul of the AIDA-X design system—obsidian chassis surfaces, warm bronze faceplates, cream amp knobs, and high-voltage acid-lime (`#9ef902`) energy—and translates it faithfully across **two tightly coupled surfaces**:

1. **The On-Device Hardware HMI (`128 × 64 px` ST7565P `mono1` LCD + 7 physical RGB LEDs + tactile controls):** Every pixel is crisp 1-bit geometry designed to be read from standing height on a dark stage. Rather than mimicking desktop gradients on a monochrome screen, the HMI uses bold inverted header pills, clean rotary-arc / bar gauges, explicit numeric readouts, and an `AX` geometric triangle boot splash—while projecting AIDA-X's acid-lime and semantic block colors directly into the room through the Dwarf's **7 RGB LEDs**.
2. **The Companion Web UI (USB / WiFi browser interface):** Renders the full-color AIDA-X boutique amp-head interface (acid-lime triangle-mosaic upper baffle, bronze faceplate, cream rotary knobs, 6-pill signal-chain strip, tri-color 60 fps meters) for rig/model/IR management, deep editing, and live hardware telemetry.

**Key Characteristics:**
- **Operate-mode precision:** Zero decorative noise on the 128×64 LCD; immediate tactile control of `GATE` → `AMP` → `EQ` → `CAB` → `DELAY` → `REVERB`.
- **Single source of truth:** Parameter names, ranges, units, conditional `PARAM1`/`PARAM2` visibility, and meter thresholds come straight from `aidadx_core::pipeline`.
- **Unified physical + screen feedback:** Turning a knob, toggling a block, or hitting input clip updates both the 128×64 display and the corresponding RGB LED in lockstep.

## Colors

The color system splits into **Companion Web UI tokens** (100% aligned with the upstream AIDA-X design system) and **Hardware Surface tokens** (1-bit LCD contrast + 7 RGB LED semantic channels).

### Primary (Web UI & Hardware Pilot Accent)
- **Acid Lime** (`#9ef902`): Signature AIDA-X brand voltage—active focus highlights, engaged amp state, and the default `MOD` pilot LED color.
- **Acid Lime Bright** (`#cdff05`): Active top-edge highlight and peak accent in the Web UI.
- **Acid Lime Deep** (`#8bf700`): Pressed/active state accent and triangle-baffle contrast edge.
- **Baffle Lime Ground** (`#a8e806`): Base color for the Web UI's geometric triangle-mosaic upper baffle.

### Semantic & Metering (Web UI & RGB LEDs)
- **Meter Green / Tuner Lock** (`#a4f44d`): Nominal signal level (`< -6 dB`) and in-tune chromatic lock (`±2 cents`).
- **Meter Yellow** (`#f4f14d`): Hot signal warning (`-6 dB .. -3 dB`) and slight detune indicator.
- **Meter Red / Clip** (`#f44d50`): Digital clipping (`>= 0 dB`), mute-on-tune warning, and error/clip flash on LEDs.
- **Block LED Palette (Hardware RGB LEDs):**
  - **AMP / Active Focus (`led-amp-lime`):** `#9ef902`
  - **GATE (`led-gate-cyan`):** `#38d9c0`
  - **EQ (`led-eq-amber`):** `#f4c84d`
  - **DELAY (`led-delay-sky`):** `#4da8f4`
  - **REVERB (`led-reverb-violet`):** `#b37cf4`
  - **Bypassed / Inactive (`led-bypass-dim`):** `#2a2e26` (low-luminance dim glow, never blinding off-state)

### Neutral & Hardware Surfaces
- **Stage Obsidian** (`#121210`), **Header Charcoal** (`#222220`), **Footer Charcoal** (`#171716`): Dark studio chassis hierarchy in the Companion Web UI.
- **Faceplate Bronze Dark / Warm** (`#1c170c` / `#2a220f`): Physical amp-head control plate in the Web UI.
- **Knob Cream / Shadow / Locked** (`#e5dfd0` / `#beb7a3` / `#7e7a70`): Tactile rotary knobs and inactive/unavailable conditioned parameters (`PARAM1`/`PARAM2` when `model_input_size() < 2`).
- **LCD Pixel On / Off** (`#e8f2d8` / `#141a10`): Logical representation of the 1-bit `ST7565P` monochrome LCD (`1` = lit pixel, `0` = dark ground) for emulator previews and design docs.

### Named Rules
- **The Acid-Lime Pilot Rule.** When AIDA-X is active and processing audio (`GLOBALBYPASS = false`), the Dwarf's `MOD` status LED glows steady `led-amp-lime` (`#9ef902`); in global bypass it pulses or dims to `led-bypass-dim` (`#2a2e26`), and flashes `led-clip-red` (`#f44d50`) on I/O clip.
- **The No-Color-Only Telemetry Rule.** Every state expressed by an RGB LED (bypass, active block, tuner lock, clipping) must also have a 1-bit pixel equivalent on the 128×64 LCD (inverted badge, solid vs. outline box, `CLIP` flag, or numeric `cents`/`dB` readout).
- **The Original Triangle-Baffle Rule (Web UI).** The Companion Web UI renders AIDA-X's geometric low-poly acid-lime triangle mosaic (from the upstream AIDA-X `background.svg` asset) in the upper amp-head baffle—never a generic perforated metal grille, vacuum tubes, or legacy purple border.

## Typography

### Companion Web UI Fonts
- **Display (`Lexend`, 700):** Rig titles and AIDA-X wordmark headers.
- **UI & Labels (`Public Sans` / `Barlow Condensed`, 500–700):** Signal-chain pills, faceplate silkscreen labels (all-caps, tracked `0.05em–0.08em`), and modal copy.
- **Numeric Telemetry (`JetBrains Mono`, 500):** Exact `dB`, `Hz`, `ms`, `%`, BPM, and model/IR filenames.

### On-Device 128×64 LCD Bitmap Fonts
All HMI text uses crisp pixel-aligned monospace bitmap glyphs with zero anti-aliasing:
- **HMI Header (`5×7 px`, bold/inverted):** Top status bar (Rig name, active block badge, CPU/WiFi/MIDI icons).
- **HMI Value (`6×10 px`):** Primary parameter values inside the 3 encoder columns (`+3.5dB`, `750Hz`, `420ms`, `A#4`).
- **HMI Micro (`4×6 px`):** Parameter labels, units, subpage pips (`I II III`), and footswitch footer assignments (`[A]`, `[B]`, `[C]`).

## Layout

### 1. On-Device HMI Grid (`128 × 64 px`, `mono1`)

The screen layout aligns with the MOD Dwarf hardware actuator positions directly above/below the display and builds on Starless's proven Dwarf pixel geometry (`hardware-descriptor.d/moddwarf-new/50-starless.json`):

```text
y=0..9    ┌──────────────────────────────────────────────────────────────┐
          │ [RIG 01] CALIFORNIA CLEAN          [IN ▐▌ OUT ▐▌]   [I·II·III]│  Top Bar (128×10 px, inverted or bordered)
y=10..11  ├──────────────────────────────────────────────────────────────┤  2px spacer / signal-chain mini-strip
y=12..48  │ ┌──────────┐   ┌──────────┐   ┌──────────┐                   │
          │ │  COL 1   │   │  COL 2   │   │  COL 3   │                   │  3 Encoder Columns
          │ │ [2,12,   │   │ [44,12,  │   │ [86,12,  │                   │  40×37 px each, 2px gutters
          │ │  40,37]  │   │  40,37]  │   │  40,37]  │                   │  (aligned to Knob 1, Knob 2, Knob 3)
          │ └──────────┘   └──────────┘   └──────────┘                   │
y=49..53  ├──────────────────────────────────────────────────────────────┤  5px Signal-Chain Strip:
          │  GT  [AMP]  EQ   CAB  DLY  RVB                               │  Active block = solid inverted pill;
          │                                                              │  Enabled = outline; Bypassed = dotted/dim
y=54..63  │ [A] BYPASS      │ [B] DELAY       │ [C] REVERB               │  Footswitch Footer (128×10 px)
          └──────────────────────────────────────────────────────────────┘
```

### 2. Hardware Control Mapping (Amp-Head Ergonomics)

| Physical Control | Primary Action (Performance / Amp View) | Secondary / Hold / Shift Action |
|---|---|---|
| **Knob 1 / 2 / 3 (Turn)** | Adjust the 3 parameters shown in Columns 1–3 of the focused block & subpage | Coarse/Fine step toggle via push-hold or `Shift` + turn |
| **Knob 1 / 2 / 3 (Push)** | Toggle boolean/enum parameter, or enter inline list picker (e.g. Amp Model / Cab IR browser) | Double-click / Shift+Push resets parameter to canonical `aidadx_core` default |
| **Subpage I / II / III** | Switch parameter page (`I`, `II`, `III`) within the currently focused AIDA-X block | LED/pip indicator shows active subpage; empty subpages are skipped |
| **Shift Button** | Open **Block & Fine-Tune Selector** (jump between `GATE`, `AMP`, `EQ`, `CAB`, `DELAY`, `REVERB`, `FINE-TUNE`, `SYSTEM/WIFI`) | Long-press: Device Settings (Backlight, I/O levels, WiFi AP, Diagnostics, Update) |
| **Footswitch A** | Configurable per-rig (default: `GLOBALBYPASS` or `GATE` / `BOOST`) | — |
| **Footswitch B** | Configurable per-rig (default: `DELAY` bypass or Tap Tempo) | — |
| **Footswitch C** | Configurable per-rig (default: `REVERB` bypass or `CAB`/Rig toggle) | — |
| **Chord A + B** | Toggle fullscreen **Chromatic Tuner** (Needle / Strobe + optional Mute) | — |
| **Chord B + C** | Enter **Rig / Bank Navigation** (Footswitch B = Prev Rig, C = Next Rig, A = Load/Exit) | — |

### 3. Default Block → Subpage Parameter Mapping (AMP Focus)

- **`AMP` Block (Default on boot):**
  - **Subpage I (Front Plate):** `INPUT` (`-12..+12 dB`) | `PARAM1` (Model Gain/Drive, locked indicator if unused) | `OUTPUT` (`-15..+15 dB`)
  - **Subpage II (Tone Core):** `BASS` | `MID` | `TREBLE`
  - **Subpage III (Power / Model):** `DEPTH` | `PRESENCE` | `MODEL` (Push to browse `.aidax`/`.json` + `NETBYPASS`)
- **`CAB` Block:**
  - **Subpage I:** `CAB IR` (Push to browse `.wav`/`.flac`) | `CAB BYP` | `EQ POS` (`POST`/`PRE`)
- **`GATE` Block:** `THRESH` | `RANGE` | `POS` (`PRE`/`POST`/`DUAL`), Subpage II: `ATTACK` | `HOLD` | `RELEASE`
- **`DELAY` Block:** `MIX` | `TIME / SYNC` | `FEEDBACK`, Subpage II: `MODE` | `MOD` | `TRAILS`
- **`REVERB` Block:** `MIX` | `DECAY` | `MODE`, Subpage II: `SIZE` | `ERA` (`70s`/`80s`/`NOW`) | `FREEZE`
- **`FINE-TUNE` (via Shift):** `BFREQ` | `MFREQ` | `TFREQ`, Subpage II: `MIDQ` | `MTYPE` | `ANTIALIAS` / `DCBLOCK`

### 4. Companion Web UI Layout

- Follows the upstream AIDA-X design system and product guidelines:
  - **Desktop / Tablet:** Horizontal boutique amp head (top bar with Rig selector, Model/IR file slots, WiFi/CPU/Hardware sync status → acid-lime triangle-mosaic baffle with `AIDA DSP` / `AX` badge → bronze faceplate with cream rotary knobs → 6-pill signal-chain strip → footer with I/O meters and Fine-Tune drawer).
  - **Mobile Portrait:** Zero-scroll compact `AMP` view with 6-pill signal-chain strip and bottom thumb bar (`Rigs`, `Tuner`, `Tap`, `I/O`), `44×44 pt` minimum touch targets.

## Elevation & Depth

- **On-Device 128×64 LCD:** Strictly flat 1-bit pixel craft—depth and hierarchy come exclusively from **polarity inversion** (solid lit background with dark text for active focus/headers), **1px solid vs. dotted borders**, and **spatial gutters** (2px between encoder columns). Never use muddy dithering behind readable text.
- **Companion Web UI:** Inherits AIDA-X's studio hardware shadow vocabulary:
  - Signal-Chain Node Shadow: `0 3px 8px rgba(0, 0, 0, 0.52)`
  - Active Lime Node Highlight: `0 3px 10px rgba(0, 0, 0, 0.58), inset 0 1px 0 rgba(205, 255, 5, 0.28)`
  - Rotary Skirt & Chrome Bushing Drop: `0 5px 10px rgba(0, 0, 0, 0.78), 0 1px 2px rgba(0, 0, 0, 0.9)`

## Shapes

- **128×64 LCD:** Crisp 1px-chamfered or square pixel boxes (`0–1px` corners), 1px horizontal hairlines, solid 2px arc/bar indicators for rotary knob positions, and clean geometric triangles for the `AX` boot splash and tuner needle.
- **Companion Web UI:** Matches the upstream AIDA-X radii (`xxs: 2px`, `xs: 4px`, `sm: 6px`, `md: 8px`, `lg: 10px`, `pill: 9999px`).

## Components

- **HMI Encoder Cell (`40×37 px`):** Top micro label (`4×6` centered, max 7 chars), middle rotary arc or horizontal bar gauge (`36×14 px`), bottom numeric value (`6×10` centered with unit). Locked/unused parameters (e.g. `PARAM2` on a snapshot model) render a dashed frame and `---` label, and dim the corresponding Knob LED.
- **HMI Signal-Chain Strip (`128×5 px` or overlay):** Compact 6-block bar (`GT`, `AMP`, `EQ`, `CAB`, `DLY`, `RVB`) showing focused block (inverted), enabled blocks (solid dot/underline), and bypassed blocks (empty).
- **HMI Fullscreen Chromatic Tuner (`128×64 px`):** Giant centered note name + accidental (`#`/`b`), horizontal cent-deviation bar with center lock diamond, numeric `±cents` and `A4` ref readout, `MUTE` badge; Footswitch/MOD LEDs lock bright `led-tuner-lock` (`#a4f44d`) within `±2 cents`.
- **HMI Inline Model / IR Browser (`128×64 px`):** Scrollable 4-row monospace list with inverted selection bar, folder/category breadcrumb in top bar, Knob 1/2 scroll + push to load immediately with non-blocking off-thread prewarm indicator.
- **HMI Boot Splash (`128×64 px`):** Geometric `AX` emblem with crisp 1-bit triangle mosaic framing, `"AIDA-X OS"` + version string, while the Linux SoC boots JACK and preloads the last active Rig.

## Do's and Don'ts

### Do:
- **Do** keep the 128×64 HMI readable from 1.5 m standing height: prefer short uppercase labels (`BASS`, `PRES`, `DLY MIX`) and large `6×10` numeric readouts over cramped multi-line prose.
- **Do** synchronize every parameter range, default, unit, and conditional `PARAM1`/`PARAM2` lock state directly from `aidadx_core::pipeline`.
- **Do** test every new HMI screen and interaction in `mod-hw-emulator` (`mhe-run` + `snap` PNGs) before deploying to physical hardware.
- **Do** keep the Companion Web UI faithful to the upstream AIDA-X palette (`#9ef902` acid-lime, `#121210` obsidian, `#1c170c` bronze faceplate, `#e5dfd0` cream knobs).

### Don't:
- **Don't** expose generic MOD pedalboard canvas chrome, plugin-store clutter, or unrelated LV2 routing menus on the default boot path.
- **Don't** invent DSP blocks or parameters that do not exist in `aidadx_core::pipeline`.
- **Don't** use dithering behind 1-bit text on the ST7565P LCD or cram more than 3 primary controls into a single encoder subpage.
- **Don't** rely on RGB LED color alone without a matching 1-bit display indicator.
- **Don't** reintroduce the legacy C++ AIDA-X purple outer window frame in the Companion Web UI.
