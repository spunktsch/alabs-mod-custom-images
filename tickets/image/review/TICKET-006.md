---
id: TICKET-006
status: review
priority: high
area: image
branch: feat/ticket-006-real-dwarf-image-builder
created: 2026-12-28
updated: 2026-12-28
---

# Reproducible `aarch64-a35` glibc-2.27 Docker Cross-Compile & Real `moddwarf-v1.14.1.1-aidax1.tar` Build

## Description
Enable end-to-end, reproducible building of a real, flashable `moddwarf-v1.14.1.1-aidax1.tar` image directly from an official MOD Dwarf `.tar` without requiring a locally prebuilt Starless `moddwarf-new:latest` Docker image:
- Build `aidadx-dwarf-daemon` (`aarch64-unknown-linux-gnu`, `-C target-cpu=cortex-a35`, `--features jack`) inside a lightweight `ubuntu:18.04` (glibc 2.27 + GCC 7.5 `<= GLIBCXX_3.4.28`) Docker container linked against the real `libjack.so` extracted from the base MOD Dwarf `.tar`.
- Allow `create-image moddwarf-new build <base.tar> aidax1` to keep the official MOD base `mod-ui`, `mod-host`, and `mod-system-control` intact when building `aidax*` images without a local Starless `moddwarf-new:latest` Docker image (since `mod-ui.service` and `mod-host.service` are masked in AIDA-X OS).
- Build and verify the real `moddwarf-v1.14.1.1-aidax1.tar` end-to-end through `scripts/verify-dwarf-image.sh` and `scripts/build-aidax-daemon.sh --check-abi`.

## Acceptance Criteria
- [x] `scripts/Dockerfile.aidax-aarch64` (`ubuntu:18.04`, glibc 2.27, `aarch64-linux-gnu-gcc/g++`) builds cleanly
- [x] `scripts/build-aidax-daemon.sh` / Docker build compiles `aidadx-dwarf-daemon` with `--features jack` against real `libjack.so` from `moddwarf-v1.14.1.1.tar` and passes `--check-abi` (`GLIBC <= 2.27`, `GLIBCXX <= 3.4.28`, `CXXABI <= 1.3.12`)
- [x] `mod-dwarf-controller.bin` (208,364 bytes) compiles cleanly with `arm-none-eabi-gcc`
- [x] `create-image moddwarf-new build images/templates/moddwarf-v1.14.1.1.tar aidax1` produces `moddwarf-v1.14.1.1-aidax1.tar` + `.sha1` and passes `scripts/verify-dwarf-image.sh`
- [x] Full `scripts/test-dwarf-image.sh` (28/28) verified

## Checklist
- [x] Feature branch created off `aidax-dwarf`
- [x] Docker glibc-2.27 cross-compile implemented & ABI verified
- [x] `create-image` `aidax*` standalone path verified
- [x] Real `moddwarf-v1.14.1.1-aidax1.tar` built & verified
- [x] PR created against `aidax-dwarf`
