# EFR32MG2X Rust Support

Rust for the Silicon Labs EFR32MG2x family. The board this is developed and measured on is an **EFR32MG24B220F1536IM48**
(the XIAO MG24 Sense), which is why the part number appears everywhere below.

[![Build and Test](https://github.com/bitscrafts/EFR32MG2X-RS/actions/workflows/build-and-test.yml/badge.svg?branch=master)](https://github.com/bitscrafts/EFR32MG2X-RS/actions/workflows/build-and-test.yml)
[![Code Quality](https://github.com/bitscrafts/EFR32MG2X-RS/actions/workflows/quality-checks.yml/badge.svg?branch=master)](https://github.com/bitscrafts/EFR32MG2X-RS/actions/workflows/quality-checks.yml)
[![Documentation](https://github.com/bitscrafts/EFR32MG2X-RS/actions/workflows/docs.yml/badge.svg?branch=master)](https://bitscrafts.github.io/EFR32MG2X-RS/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
![no_std](https://img.shields.io/badge/no__std-supported-success.svg)
![Target](https://img.shields.io/badge/target-thumbv8m.main--none--eabihf-informational.svg)
[![Cortex-M33](https://img.shields.io/badge/Cortex--M33-EFR32MG24B220-lightgrey.svg)](https://www.silabs.com/wireless/zigbee/efr32mg24-series-2-socs)

![XIAO MG24 Sense on the XIAO Expansion Base](docs/images/xiao-mg24-sense.jpg)

*XIAO MG24 Sense in the XIAO Expansion Base running `base_env_display`: the panel carries the BME680's compensated
readings (temperature, pressure, humidity), with the sensor and a microphone breakout beside it. Measured and dated
2026-11-15. The carrier itself was later found faulty — a rail short that heats and silences the module; see
`docs/01-getting-started/EXPANSION-BASE-SWD-FAULT-2026-11-15.md`) — and is away for replacement, so what was measured with
it stands on that date and the examples that need it say so until another one is on the bench.*

Rust Peripheral Access Crate (PAC) and Hardware Abstraction Layer (HAL) for Silicon Labs EFR32MG24 wireless SoCs.


```
--------> This project is under deep implementation process!! use with caution!

- PAC published, did some cleaning and preparing for the hal publising all examples working.
- Managed to make pac, hal and bsp examples to work plus initial ble (working with CI).
- Begin writing the book on supporting new hardware in rust, check it!
- From our last iteraction (about an year) SILABS was bought! Now TI!
- Returned to work, bought a new board (i managed to break the swd pads on the old one) and expansion board
- Managed to unbrick the board, proceed with testing.
- Almost finished the bluetooth support (easier than i thought) now, comparing other vendors implementation.
- Silabs forum's topic on the bricked device: https://community.silabs.com/s/question/0D7Vm00000DHJRlKAP
- Actually, I do have a bricked board, Seeed support is useless (you can't post on the forums, email is inexistent!)
- That’s my first attempt at supporting a mcu in rust (lots of research using llm's for best practices) so please, be patient :)

```

> **Documentation**: https://bitscrafts.github.io/EFR32MG2X-RS/efr32mg2x_hal/index.html

> ✅ **Status**: Bluetooth 5.3 LE works on hardware -- beacon advertising, scanning, connections, a GATT server with
> read, write and notify, and the BME680 published as the standard Environmental Sensing service, verified on a phone.
> Pairing (D2f) and the BME680 gas reading (D2g) are the open items; see "The BLE part, honestly" below. Next phases:
> D3 (Zigbee) / Phase E (Application Development).

## Overview

This project aims to provide first-class Rust support for the Silicon Labs EFR32MG24 family of wireless microcontrollers. The EFR32MG24 is a powerful ARM Cortex-M33 based SoC with integrated 2.4 GHz radio supporting Zigbee, Thread, Matter, and Bluetooth LE protocols.

### Target Device

**EFR32MG24B220F1536IM48-B** (Seeed Studio XIAO MG24 Sense):
- **Core**: ARM Cortex-M33 @ 78 MHz with FPU, DSP, and TrustZone
- **Memory**: 1536 KB Flash, 256 KB RAM
- **Radio**: 2.4 GHz multiprotocol (Matter, Zigbee 3.0, Thread, BLE 5.3)
- **Security**: Secure Vault with hardware crypto acceleration
- **Package**: 48-pin QFN (B-series, high-power radio variant)

## Project Structure

```
EFR32MG24/
├── crates/efr32mg2x-pac/              # Peripheral Access Crate (register-level)
├── crates/efr32mg2x-hal/              # Hardware Abstraction Layer (driver-level)
├── crates/efr32mg24-bluetooth-sys/    # Bluetooth 5.3 LE stack (BGAPI FFI bindings)
├── crates/efr32mg24-rail-sys/         # RAIL radio abstraction (FFI bindings)
├── crates/xiao-mg24-bsp/              # Board Support Package (XIAO MG24 Sense)
├── apps/                       # NOT part of the HAL: product firmwares built from these crates,
│                               # excluded from the workspace (see apps/README.md)
├── docs/                       # Documentation, plans, and findings
├── CLAUDE.md                   # Project instructions for Claude Code
└── README.md                   # This file
```

## Current Status

### Project Timeline

```mermaid
gantt
    title EFR32MG24 HAL Development Roadmap
    dateFormat YYYY-MM-DD
    section Phase P
    Project Prep         :done, p, 2025-12-02, 2d
    section Phase A
    Essential Peripherals :done, a, 2025-12-04, 1d
    section Phase B
    Communication Periphs :done, b, 2025-12-04, 15d
    section Phase C
    Advanced Peripherals  :done, c, 2025-12-19, 9d
    section Phase D
    D0 Radio Prep        :done, d0, 2025-12-27, 1d
    D1 RAIL Foundation   :done, d1, 2025-12-28, 1d
    D2 Bluetooth 5.3 LE  :done, d2, 2025-12-28, 6d
    section Phase D2 - on hardware
    D2a Stack on the board  :done, d2a, 2026-11-09, 4d
    D2b Advertise and scan  :done, d2b, 2026-11-12, 2d
    D2c GATT read/write/notify :done, d2c, 2026-11-13, 1d
    D2d Example matrix      :done, d2d, 2026-11-14, 1d
    D2e BME680 on a phone   :done, d2e, 2026-11-14, 1d
    D2f Pairing and bonding :active, d2f, 2026-11-15, 5d
    D2g BME680 gas resistance :d2g, after d2f, 3d
    section Phase D
    D3 Zigbee 3.0        :d3, after d2g, 7d
    D4 Thread/Matter     :d4, after d3, 7d
    section Phase E
    Security Features    :e, after d4, 14d
```

### Phase Progress

| Phase | Focus | Status | Progress |
|-------|-------|--------|----------|
| **P** | Project Preparation | ✅ Complete | 4/4 (100%) |
| **A** | Essential Peripherals | ✅ Complete | 3/3 (100%) |
| **B** | Communication | ✅ Complete | 4/4 (100%) |
| **C** | Advanced Peripherals | ✅ Stage 1 Complete | 5/5 Stage 1 (DMA Stage 2-4 deferred) |
| **D0** | Radio Preparation | ✅ Complete | 3/3 (100%) |
| **D1** | RAIL Foundation | ✅ Complete | 1/1 (100%) |
| **D2** | Bluetooth 5.3 LE | ✅ Complete | 5/5 (100%) |
| **D2a** | Stack on the board | ✅ Complete | 1/1 (100%) |
| **D2b** | Advertise and scan | ✅ Complete | 2/2 (100%) |
| **D2c** | GATT read/write/notify | ✅ Complete | 3/3 (100%) |
| **D2d** | Example matrix on hardware | ✅ Complete | 13/13 examples run |
| **D2e** | BME680 on a phone | ✅ Complete | 3/3 characteristics |
| **D2f** | Pairing and bonding | ⏳ Open | 0/1 (PSA layer done, security manager open) |
| **D2g** | BME680 gas resistance | ⏳ Planned | 0/1 |
| **D3** | Zigbee 3.0 | ⏳ Planned | 0/4 (0%) |
| **D4** | Thread/Matter | ⏳ Planned | 0/4 (0%) |
| **E** | Security Features | ⏳ Planned | 0/3 (0%) |

### Project Metrics

Every number below is counted by `scripts/check-root-readme.py`, which `scripts/gate.sh` runs: it recomputes each one
from the tree and fails the gate when this page disagrees. Numbers on a page drift because nobody checks them -- this
one said "12 peripheral modules" and "83 files, 26 of them checked" while the HAL had far more modules and the tree
built over a hundred example targets.

**Workspace**: 33 crates
- `crates/`: 10 -- the hardware stack, one direction only (`efr32mg2x-pac` (138,448 lines, 133 peripherals) <-
  `efr32mg2x-hal` <- the BSPs), plus `efr32mg24-rail-sys` (3,974 FFI bindings), `efr32mg24-bluetooth-sys` (4,307 BGAPI
  bindings), `efr32mg24-radio`, `efr32mg24-emlib-sys`, `efr32mg2x-cmsis-stubs` and `embassy-efr32`
- `libraries/`: 23 -- domain policy with no hardware, built and tested on the host
- outside the workspace, built by their own scripts: `efr32mg2x-bootloader`, `efr32mg2x-bootloader-test-app`

**HAL modules**: 32 public modules (`pub mod` in `crates/efr32mg2x-hal/src/lib.rs`): `acmp`, `adc`, `aes`, `alias`,
`board`, `burtc`, `bus`, `clock`, `delay`, `dma`, `dwt`, `emu`, `eusart`, `extint`, `gpcrc`, `i2c`, `letimer`, `mvp`,
`pcnt`, `pin`, `prelude`, `prs`, `pwm`, `record`, `route`, `rtc`, `sleep`, `spi`, `sysrtc`, `timer`, `usart` and `wdog`.

Four names that used to be in that list are gone, and their absence is the point: `display`, `sensors`, `microphone`
and `buzzer` are parts of a board, not of the chip, so they live in the BSP crates now. `alias` was missing from this
list while it was in the source. This paragraph is checked against `lib.rs` by `scripts/check-root-readme.py`, which is
why the list is written out rather than described.

**Examples**: every example of every crate compiles, and `scripts/check-examples-build.sh` prints the count in its
verdict (`N example(s) build, across M crate(s)`). The number is not repeated here on purpose: it was written out in
this file and in `scripts/templates/readme-hal.tmpl` until 2026-11-27, and went stale four times in one day
line, which this page quotes rather than fixes by hand. That script builds every example with the features it declares
and fails if one does not compile; the Bluetooth and BSP examples declare `required-features`, so a plain
`cargo build --examples` skips them silently. The other 15 `.rs` files under `crates/*/examples/` are shared modules
(`examples/common/`, `examples/fall_detector/`), not targets.

**Build Status**: All examples compile successfully with zero errors; `scripts/gate.sh` reports `VERDICT: PASS`

### ✅ Completed Phases

**Phase P - D1** (December 2-28, 2025):
- Project Preparation (research, PAC generation, build system)
- Essential Peripherals (GPIO, CMU, Delay)
- Communication Peripherals (USART, I2C, SPI, Timer/PWM)
- Advanced Peripherals (ADC, DMA, EMU, RTC, WDOG)
- RAIL Foundation (efr32mg24-rail-sys with 3,974 FFI bindings)

**Phase D2 - Bluetooth 5.3 LE** ✅ (December 28, 2025 - January 3, 2026 - Complete):
- ✅ efr32mg24-bluetooth-sys crate with BGAPI bindings (4,307 lines) + safe blocking API
- ✅ XiaoBle BSP: advertiser + GATT server + event system with automatic connection management
- ✅ XiaoBle safe wrapper (80% code reduction vs raw FFI)
- ✅ 10 BLE/sensor examples (4 bluetooth-sys FFI + 6 BSP integration)
- ✅ BLE Event System (poll_event, automatic connection management)
- ✅ C2-DMA.2: LDMA peripheral-to-memory transfers with circular buffers
- ✅ D2-MIC.1: MSM381ACT001 analog microphone driver (16 kHz audio streaming)

### Next Up

- [ ] **D2f**: Bluetooth pairing and bonding (the PSA layer is written and verified; the security manager fails before the key exchange)
- [ ] **D2g**: BME680 gas resistance (heater, `res_heat` and the `par_g*` curves)
- [ ] **D3**: Zigbee 3.0 protocol stack integration
- [ ] **D4**: Thread/Matter support
- [ ] **Phase E**: Security features (AES, SHA, Secure Vault)
- [ ] **C2-DMA async beyond one leg**: peripheral-triggered waits, per-descriptor callbacks, EM2 sleep
- [ ] **C6-Test**: Hardware validation on XIAO MG24 Sense

### What runs on the board today (measured, 2026-11-14)

Every row below was measured on hardware with a machine watching the radio from outside. The board's own report is
never the evidence: an example whose job is to transmit passes only when something else sees it on the air.

| example | layer | what proves it |
|---|---|---|
| `pac_led_blink`, `hal_led_blink`, `module_led_blink`, `base_led_blink` | PAC → BSP | the pin is read back toggling, not assumed |
| `pac_bme680`, `pac_env_display`, `base_env_display` | PAC → BSP | compensated temperature, pressure and humidity, on the panel |
| `hal_mic_level`, `module_mic_level` | HAL | RMS over 128 samples, the LED follows the level |
| `hal_imu_read`, `module_imu` | HAL | accelerometer identity and three axes |
| `ble_beacon` | radio | `Name (complete): xiao-mg24` seen by a scanner |
| `ble_scanner` | radio | decodes a known address, with a control run that does not |
| `ble_advertise_custom` | radio | a 9-byte manufacturer frame with a live counter |
| `ble_gatt` | radio | a client connects, reads, writes and subscribes; the firmware echoes the written bytes in its notifications |
| `base_ble_env_gatt` | BSP | the BME680 as a standard Environmental Sensing service, read and notified, verified on a phone |
| `module_ble_beacon`, `module_ble_motion`, `module_ble_fall`, `base_ble_env` | BSP | sensor data in the advertising payload |
| `ble_diag`, `ble_boot_probe`, `ble_rail_then_stack` | radio | transmit counters, boot status, crystal frequency |

### The BLE part, honestly

**Works:** advertising (connectable and not), scanning, connections, a GATT server with read, write and notify, and a
sensor published as the standard `0x181A` Environmental Sensing service -- temperature `0x2A6E`, humidity `0x2A6F`,
pressure `0x2A6D`. A generic phone app labels and decodes those without any profile document from us.

**Does not work, and is not in the product build:** pairing and bonding. The security manager is a catalogue option
that is deliberately off. With it enabled a pairing request is accepted and then fails at a DHKey check **without any
cryptographic function being called** (`pg=0 pe=0 pa=0`), which puts the fault before the key exchange rather than in
it. See [`docs/04-reference/BLE-STATUS.md`](docs/04-reference/BLE-STATUS.md).

**The advertising rate is unmeasured.** The only adapter available captures roughly 8% of what is on the air, so counts
cannot be turned into a rate without a controllable receiver.

### Quick start

```bash
# Everything the gate checks: build every crate, clippy at zero, host tests, examples, message buffers
bash scripts/gate.sh

# Every example with the features it declares (the Bluetooth and BSP ones are skipped by `cargo --examples`)
bash scripts/check-examples-build.sh

# Flash one example and run it. The script refuses a load address that would overwrite the bootloader and verifies
# the image by reading it back.
cargo build --release --target thumbv8m.main-none-eabihf -p efr32mg24-radio \
  --example ble_gatt --features "ble gatt stack"
FLASH_HOST=<bench-host> bash scripts/flash.sh \
  target/thumbv8m.main-none-eabihf/release/examples/ble_gatt --confirm --run
```

`FLASH_HOST` is the machine the debug probe is attached to; the scripts reach it over SSH and speak to the target with
OpenOCD. Nothing in the repository depends on a particular host.

### A note on the evidence

Several checks here exist because a green check once passed while the thing it checked was broken: a scan that
reported nothing because the *scanner* was the bottleneck, a GATT read answered from the host's cache, a mailbox
record that survived a reset and was read as the current one. Where a document states a result, it states how it was
measured and what would make it false.


## PAC (Peripheral Access Crate)

### Generation Success

The PAC has been successfully generated from Silicon Labs official SVD files for the Seeed Studio XIAO MG24 Sense hardware.

**Target Device**: EFR32MG24B220F1536IM48-B (B-series, high-power radio variant)

**SVD Source**:
- Silicon Labs Gecko Platform DFP 2025.6.2
- 41 device variants available (27 A-series + 14 B-series)
- Official distribution from Silicon Labs CMSIS-Pack

**Generated PAC**:
- 138,448 lines of Rust code (14 MB source)
- 133 peripherals accessible
- Compilation time: ~2.6 minutes
- Output: 112 MB .rlib
- Edition 2021

**Critical Issue Resolved**:
- Initial SVD files from community repo (A020) didn't match hardware (B220)
- Obtained official DFP pack with all 41 EFR32MG24 variants
- Selected correct B220 SVD for XIAO MG24 Sense hardware
- Previous A020 PAC preserved in `crates/efr32mg2x-pac/src_backup_a020/` for reference

### PAC Generation Commands

```bash
# Install svd2rust with locked dependencies (required)
cargo install svd2rust --locked  # v0.37.1

# Generate PAC from SVD
cd efr32mg2x-pac
svd2rust -i svd/EFR32MG24B220F1536IM48.svd \
         --target cortex-m \
         -o src/

# Format and build
cargo fmt
cargo build --target thumbv8m.main-none-eabihf
```

**Important**: Use `--locked` flag to pin transitive dependencies. Without it, version conflicts cause proc-macro2 errors.

### Documentation

See detailed PAC documentation:
- [docs/04-reference/pac/SVD_PACK_EXTRACTION.md](docs/04-reference/pac/SVD_PACK_EXTRACTION.md) - How we obtained all 41 SVD files from official DFP pack
- [docs/04-reference/pac/B220_VS_A020_COMPARISON.md](docs/04-reference/pac/B220_VS_A020_COMPARISON.md) - B220 vs A020 peripheral comparison
- [docs/04-reference/hardware/XIAO_MG24_HARDWARE.md](docs/04-reference/hardware/XIAO_MG24_HARDWARE.md) - Target hardware specifications

## Development Plan

See [docs/03-development/PLAN.md](docs/03-development/PLAN.md) for the complete development roadmap.

**Current Progress: Phase D2 on hardware (Bluetooth 5.3 LE verified; D2f pairing and D2g gas open)**

1. **Phase P**: Project Setup, PAC Generation, build system (complete)
2. **Phase A**: HAL Core - GPIO, CMU, Delay with hardware register access (complete)
3. **Phase B**: HAL Communication - USART, I2C, SPI, Timers/PWM (complete)
4. **Phase C**: HAL Advanced - ADC, DMA (Stages 1-2), EMU, RTC, WDOG (complete)
5. **Phase D0-D1**: Radio Foundation - RAIL FFI bindings (complete)
6. **Phase D2**: Bluetooth 5.3 LE - BGAPI stack, XiaoBle BSP, microphone driver (complete)
7. **Phase D3-D4**: Zigbee 3.0, Thread/Matter (planned)
8. **Phase E**: Security features (AES, SHA, Secure Vault) (planned)
9. **Future**: Hardware testing, Embassy async, ecosystem

## Documentation

**Complete documentation index**: [docs/INDEX.md](docs/INDEX.md)

### The book

**[Rust Embedded Hardware Support — A Complete Guide Using the Silicon Labs EFR32MG24](Rust-Embedded-Hardware-Support.pdf)**
-- 170 pages, built from the sources under [`docs/06-book/`](docs/06-book) on every push. The examples that the book
quotes are runnable from [`efr32mg2x-examples`](https://github.com/bitscrafts/efr32mg2x-examples). Every code listing in it is parsed by CI and
every reference is checked against a real label and a real file, so the PDF cannot quietly rot away from the code.

### Quick Links

- **[docs/INDEX.md](docs/INDEX.md)** - Complete documentation index
- **[docs/03-development/BACKLOG.md](docs/03-development/BACKLOG.md)** - What is open, in order, with the evidence
- **[docs/04-reference/BLE-STATUS.md](docs/04-reference/BLE-STATUS.md)** - The Bluetooth state, measured
- **[docs/03-development/STATUS.md](docs/03-development/STATUS.md)** - Current project status (what's done, what's next)
- **[docs/03-development/PLAN.md](docs/03-development/PLAN.md)** - Development roadmap (9-phase plan)
- **[docs/04-reference/hardware/XIAO_MG24_HARDWARE.md](docs/04-reference/hardware/XIAO_MG24_HARDWARE.md)** - Target hardware details
- **[docs/04-reference/pac/B220_VS_A020_COMPARISON.md](docs/04-reference/pac/B220_VS_A020_COMPARISON.md)** - Current PAC analysis
- **[docs/02-architecture/hal/HAL_STRUCTURE_PLAN.md](docs/02-architecture/hal/HAL_STRUCTURE_PLAN.md)** - HAL architecture plan
- **[scripts/README.md](scripts/README.md)** - Build and flashing scripts documentation
- **[CLAUDE.md](CLAUDE.md)** - Project instructions for Claude Code

## Why EFR32MG24?

The EFR32MG24 is particularly interesting for Rust embedded development:

- **Modern Architecture**: Cortex-M33 with TrustZone (memory safety + Rust safety = 🎯)
- **Wireless Protocols**: Native support for Matter, Thread, Zigbee (growing IoT markets)
- **Low Power**: Sub-µA sleep modes ideal for battery applications
- **Security Features**: Hardware crypto + Secure Vault + Rust = maximum security
- **Untapped Market**: No existing Rust support for Series 2 devices (pioneer opportunity)

## Related Projects

### Similar Chip Families

- [stm32-rs](https://github.com/stm32-rs/stm32-rs) - STM32 family (most mature)
- [nrf-rs](https://github.com/nrf-rs/nrf-hal) - Nordic nRF52/53 (excellent HAL)
- [rp-rs](https://github.com/rp-rs/rp-hal) - Raspberry Pi RP2040 (official support)
- [esp-rs](https://github.com/esp-rs/esp-hal) - Espressif ESP32 (vendor-backed)

### Silicon Labs Rust (Legacy)

- [efm32-rs](https://github.com/efm32-rs) - EFM32 Series 0/1 only (last update 2023)
- [em32-rs](https://github.com/em32-rs/wg) - Working group (largely inactive)
- [chrysn/efm32gg-hal](https://github.com/chrysn/efm32gg-hal) - Minimal GPIO-only HAL

**Note**: None of the above support EFR32 Series 2 devices (MG21/MG24/MG26).

## Prerequisites

### Software

- Rust 1.70+ with `thumbv8m.main-none-eabihf` target
- svd2rust (PAC generation)
- form (code organization)
- cargo-binutils (optional, for binary inspection)

### Hardware (for testing)

- xG24-DK2601B EFR32MG24 Development Kit (~$50)
- J-Link debug probe or Silicon Labs WSTK board
- Silicon Labs Simplicity Commander (for flashing)

## Building

```bash
# Install Rust target for Cortex-M33
rustup target add thumbv8m.main-none-eabihf

# Install svd2rust with locked dependencies (if regenerating PAC)
cargo install svd2rust --locked

# Build workspace
cargo build --release --target thumbv8m.main-none-eabihf
```

**Build Results**:
- PAC: 112 MB .rlib with 133 peripherals
- HAL: 32 public modules -- the list is above, counted from `lib.rs`, and not repeated here. It used to be here as well,
  and this second copy still named `buzzer`, `display`, `microphone` and `sensors` a day after they left the crate:
  a fact written down twice is a fact that will disagree with itself.
- Clean Compilation: no errors, no warnings (`scripts/gate.sh` runs clippy on every crate)

## Contributing

This project is in early development. Contributions are welcome!

Areas where help is needed:
- HAL peripheral implementations (GPIO, USART, I2C, SPI, Timers, ADC, etc.)
- Testing on hardware (xG24-DK2601B dev kit)
- Documentation and examples
- embedded-hal v1.0 trait implementations
- Embassy async support

## Resources

### Official Silicon Labs

- [EFR32MG24 Product Page](https://www.silabs.com/wireless/zigbee/efr32mg24-series-2-socs)
- [Silicon Labs Community](https://community.silabs.com/)
- [Simplicity SDK](https://github.com/SiliconLabs/simplicity_sdk) (C/C++)

### Rust Embedded

- [Embedded Rust Book](https://docs.rust-embedded.org/book/)
- [embedded-hal](https://github.com/rust-embedded/embedded-hal)
- [awesome-embedded-rust](https://github.com/rust-embedded/awesome-embedded-rust)
- [Rust Embedded Matrix Chat](https://matrix.to/#/#rust-embedded:matrix.org)

### SVD & Code Generation

- [CMSIS-SVD Specification](https://www.keil.com/pack/doc/CMSIS/SVD/html/)
- [svd2rust](https://github.com/rust-embedded/svd2rust)
- [svdtools](https://github.com/stm32-rs/svdtools) (SVD patching)

### SVD Files Source

- [cortex-debug-dp-efr32mg24](https://github.com/silabs-EricB/cortex-debug-dp-efr32mg24)
- ARM Keil Device Family Packs

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

## Acknowledgments

- Silicon Labs for the EFR32MG24 SoC and documentation
- Rust Embedded Working Group for tooling and guidance
- stm32-rs project for organizational patterns
- All contributors to the Rust embedded ecosystem

---

**Project Status**: Phase D2 on hardware -- Bluetooth verified from a phone as well as from the bench (HAL + RAIL FFI + Bluetooth stack + both BSPs + microphone driver); pairing (D2f) and BME680 gas (D2g) open
**Last Updated**: 2026-06-28
**Maintainer**: Marcelo Correa <mvcorrea+github@gmail.com>
**Repository**: https://github.com/bitscrafts/EFR32MG2X-RS
