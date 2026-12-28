# PRD — MOD Dwarf Firmware Image & `aarch64-a35` Cross-Compile (`TICKET-005`)

- **Ticket:** `TICKET-005`
- **Status:** Active
- **Target Platform:** MOD Dwarf (`moddwarf-new`, Quad-Core ARM Cortex-A35, `aarch64-unknown-linux-gnu`)
- **Output Artifact:** `images/moddwarf/moddwarf-<base-version>-aidax<N>.tar` + `.tar.sha1`

---

## 1. Goals

1. **Repeatable `aarch64-a35` Cross-Compilation (`scripts/build-aidax-daemon.sh`):**
   - Compiles `daemon/` (`aidadx-dwarf-daemon` + `aidadx_core` + C++17 `aidadx_rtneural`) for `aarch64-unknown-linux-gnu` tuned with `-C target-cpu=cortex-a35`, linking against `libjack` when `--jack` is enabled (or host target via `--target host` for desktop/CI verification).
2. **Brick-Proof `create-image` Integration:**
   - Activated automatically when running `./create-image moddwarf-new build <base.tar> aidax<N>` (`[[ "$VERSION" == aidax* ]]`), keeping upstream Starless builds untouched.
   - Every single rootfs write runs strictly through `asroot` (`fakeroot -i ... -s ...`) so root ownership and setuid binaries (such as `/sbin/reboot`) are never corrupted.
   - Preserves `restore.tar.xz` verbatim so `Footswitch A` + `Knob 1` USB mass-storage recovery mode always allows flashing back official MOD OS or Starless.
3. **Zero-Duplication Companion Web UI Packaging:**
   - Copies the canonical AIDA-X Web UI (`AIDAX_WEBUI_DIR`, defaulting to `../AIDA-X/docs/ui-preview`) into `/usr/share/aidax/webui/` inside the image.
4. **Dedicated `systemd` Service (`rootfs.d/moddwarf-new/etc/systemd/system/aidadx-dwarf.service`):**
   - Starts after `jack.service` and `mod-system-control.service`.
   - Masks `mod-ui.service` and `mod-host.service` in `aidax*` images so `aidadx-dwarf-daemon` has exclusive ownership of `/dev/ttyS3` (HMI UART), JACK audio ports, and HTTP port `80`.
   - Grants RT priority (`LimitRTPRIO=95`, `LimitMEMLOCK=infinity`) for glitch-free neural amp inference.

---

## 2. Build & Flash Workflow

```bash
# 1. Cross-compile aidadx-dwarf-daemon for MOD Dwarf (Cortex-A35)
./scripts/build-aidax-daemon.sh --target aarch64 --jack

# 2. Pack flashable MOD Dwarf image from official base tar
./create-image moddwarf-new build images/templates/moddwarf-1.14.0.3370.tar aidax1
```
