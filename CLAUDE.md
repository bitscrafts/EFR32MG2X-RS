# EFR32MG24 Project Instructions

<!-- OPERATOR-RULE: do not remove; see also /projects/AGENTS.md -->
# HARD RULE — an agent never acts on the operator's behalf

The operator's words (2026-11-27, verbatim): **«nao pode agir por mim!!! nem utilizar de contas sem o meu pedido explicito!»**

- **Never act in the operator's name**: decisions, commitments, words addressed to third parties and deliveries are
  his. The agent prepares the draft, shows it, and waits.
- **Never use his accounts without an explicit request in the same conversation** -- email, Drive, Classroom, SIGAA,
  GitHub, calendar, cloud. An explicit request covers *that* action, not the next one.
- **Reading is not writing.** Looking something up and verifying does not authorise sending, publishing, deleting,
  commenting, opening a PR or committing.
- **An ambiguous request resolves to the safe side.** "Send it to the professor" means: prepare the email in a file and
  give back the path. "Reply" means the same.
- Enforcement: `/root/.hermes/hooks/operator-account-guard.sh` (pre_tool_call, fail_closed) blocks email to any recipient
  other than the operator himself. Violated 2026-11-26, with an email to the professor of CC0452.

## HARD RULE — nothing but English, in every file of this repository

**Everything that lands in this tree is English**: identifiers and comments, documentation, the strings the firmware
prints, test names, commit messages, file names. The conversation with the operator is in Portuguese and the
deliverables sent to him are in Portuguese; the repository is not, and no part of it is exempt.

This is not a preference about style. A claim written in a language the reader cannot read cannot be verified, and
everything this project claims rests on being verifiable. A measurement recorded in Portuguese asks the next reader to
trust it instead of checking it.

Two exemptions, both about evidence rather than language:

1. **A quotation stays in the words that were spoken** -- the operator's own sentences inside guillemets («...»), and
   anything reproduced verbatim from a vendor, a datasheet, or a device. Translating a quotation makes it a paraphrase,
   and a paraphrase cannot be checked against what was actually said. The measured values inside those quotations are
   never touched either: «antes=0x6a erro=1 depois=0x6a» stays as the device printed it, with the English labels
   reproduced beside it.
2. **`_trash/` is not read.** Parked files are parked, not published.

Enforcement, so that it cannot be talked past: `scripts/check-language.sh` counts Portuguese markers in every `.md`,
`.sh`, `.py`, `.toml`, `.rs`, `.yml` and `.tex` file and the gate runs it; `scripts/language-budget.txt` holds the
ceiling, and **the count may only fall** -- a commit that raises it fails the gate. Full policy, the marker list and the
reasoning behind it: `docs/05-operations/LANGUAGE-POLICY.md`.

It had been violated for months while a check certified the tree clean, because that check counted accented characters
and unaccented Portuguese carries none. The instrument was wrong, so the defect became a certified one -- the failure
mode the rest of these rules exist to prevent.


## HARD RULE — no publication without an express order

**Never run `cargo publish`, `cargo yank`, or anything else that writes to crates.io — at any time, for any crate,
including a `--dry-run` presented as a step towards publishing — unless the user has given an express, explicit order in
that same conversation.** An ambiguous or enthusiastic line ("podemos publicar", "we could ship this") is not an order;
ask and wait for a clear yes. Violated on 2026-11-15: an attempt was made on the strength of one ambiguous sentence, after
the standing instruction had been "publish nothing for now". The upload failed only because the registry token was
missing; the intent is the defect, not the outcome.

The repository is allowed to *verify* that a package would be publishable — `scripts/check-publishable.py`,
`gen-crate-readme.py --check`, `cargo package --list` — and the gate runs those. Reading, packaging and listing are fine.
Sending bytes to crates.io is not.

**And the manifests now say it too (2026-11-27):** every package carries `publish = false`, including `efr32mg2x-pac`
(already on the registry at 0.1.1) and `efr32mg2x-hal` (withdrawn, and the only candidate). Lifting that line from a
manifest *is* the visible act of publishing, and `scripts/check-publishable.py` — in the gate — fails while it is
absent from any package. The rule stopped being a sentence an agent could talk itself past.

## Project Context

This project provides Rust support (PAC + HAL + radio + Bluetooth) for the Silicon Labs EFR32MG24 wireless MCU.

**Status**: the radio works on hardware and a phone can use it -- advertising, scanning, connections, GATT
read/write/notify, and the BME680 published as the standard Environmental Sensing service (`base_ble_env_gatt`,
verified with nRF Connect). every example target compiles -- `scripts/check-examples-build.sh` prints the count in its verdict, and it is not repeated here and `scripts/gate.sh` reports
`VERDICT: PASS`. Open inside Phase D2: **D2f pairing** (the PSA layer is written and verified; the security manager
fails before the key exchange, so it stays out of the product build) and **D2g BME680 gas resistance**. Next phases:
D3 (Zigbee) / Phase E (Application Development). The Gantt and the phase table are in `README.md`; the open items with
their evidence are in `docs/03-development/BACKLOG.md`.

**Target Hardware**: Seeed Studio XIAO MG24 Sense (EFR32MG24B220F1536IM48-B)

**Key Documentation** (SSOT-organized under `docs/`):
- [docs/03-development/PLAN.md](docs/03-development/PLAN.md) - Development roadmap (9 phases)
- [docs/03-development/STATUS.md](docs/03-development/STATUS.md) - Current implementation status
- [docs/03-development/BACKLOG.md](docs/03-development/BACKLOG.md) - Feature backlog and TODOs
- [docs/02-architecture/IDENTIFIER_SCHEME.md](docs/02-architecture/IDENTIFIER_SCHEME.md) - Hierarchical identifier specification
- [docs/02-architecture/TERMINOLOGY.md](docs/02-architecture/TERMINOLOGY.md) - Phase/Stage terminology reference
- [docs/INDEX.md](docs/INDEX.md) - Complete documentation index
- [README.md](README.md) - Project overview and quick start

## Terminology and Identifiers

**IMPORTANT**: This project uses a two-level development hierarchy with unique identifiers:

### Hierarchy Levels

1. **Project Phases** (A, B, C, D...) - Overall HAL development roadmap milestones
   - Scope: Multiple peripherals across months
   - Example: "Phase C - Advanced Peripherals"

2. **Module Stages** (1, 2, 3...) - Incremental rollout within a single peripheral
   - Scope: Single module features across days/weeks
   - Example: "DMA Stage 1 - Memory-to-memory transfers"

**Always use**: "Phase C: DMA Stage 1 Complete" (NOT "Phase C: DMA Phase 1")

### Hierarchical Identifiers

Every work item has a unique identifier: **`[PHASE][STAGE]-[MODULE].[SUBSTAGE]`**

**Examples**:
```
A1-GPIO      = Phase A, Stage 1: GPIO module
B4-Timer     = Phase B, Stage 4: Timer/PWM
C2-DMA.1     = Phase C, Stage 2 (DMA), Substage 1 (memory-to-memory)
C3-EMU       = Phase C, Stage 3: Energy Management Unit
```

**Benefits**: Globally unique, self-documenting, sortable, searchable

**Usage**:
- Commits: `[C2-DMA.1] feat(hal): Add memory-to-memory DMA`
- Tasks: `@identifier(C3-EMU)`
- Docs: Module headers include identifier

**References**:
- [docs/TERMINOLOGY.md](docs/TERMINOLOGY.md) - Phase/Stage terminology
- [docs/IDENTIFIER_SCHEME.md](docs/IDENTIFIER_SCHEME.md) - Complete identifier specification

## Project Structure

```
EFR32MG24/
├── Cargo.toml                      # Workspace root (31 member crates)
├── crates/efr32mg2x-pac/                  # Peripheral Access Crate (register-level)
│   ├── Cargo.toml
│   └── src/lib.rs                  # 138,448 lines, 133 peripherals (B220 variant)
├── crates/efr32mg2x-hal/                  # Hardware Abstraction Layer (driver-level)
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs                  # public modules: one per file in src/, listed in lib.rs
│   │   ├── adc/                    # IADC - 12-bit single-shot conversion
│   │   ├── clock/                  # CMU - HFXO/HFRCO/LFXO/LFRCO configuration
│   │   ├── delay/                  # SysTick delays (ms/us/ns)
│   │   ├── dma/                    # LDMA - memory-to-memory + peripheral-to-memory
│   │   ├── emu/                    # Energy Management Unit (EM0-EM4)
│   │   ├── gpio/                   # GPIO - type-safe pin modes
│   │   ├── i2c/                    # I2C master mode (I2C0/I2C1)
│   │   ├── rtc/                    # SYSRTC0 real-time counter/calendar
│   │   ├── spi/                    # SPI master mode (Spi0/Spi1/Spi2)
│   │   ├── timer/                  # TIMER0-4 with PWM
│   │   ├── usart/                  # USART0 serial communication
│   │   ├── wdog/                   # WDOG0 watchdog with lock mechanism
│   │   └── prelude.rs
│   ├── examples/                   # 41 HAL examples, one per instrument (hal_i2c_recovery, ...)
│   ├── docs/                       # HAL-specific documentation
│   ├── memory.x                    # Linker memory layout
│   ├── device.x                    # Interrupt vector table
│   └── build.rs                    # Build script
├── crates/efr32mg24-rail-sys/             # RAIL radio FFI bindings (3,974 lines)
├── crates/efr32mg24-bluetooth-sys/        # Bluetooth 5.3 LE stack (BGAPI FFI + safe blocking API)
│   └── examples/                   # 4 BLE FFI examples
├── crates/xiao-mg24-bsp/                  # Board Support Package (XIAO MG24 Sense)
│   └── examples/                   # 9 BSP examples (blink + BLE + microphone streaming)
├── crates/efr32mg24-bootloader/           # Gecko bootloader integration (workspace-excluded)
├── crates/bootloader-test-app/            # Bootloader test application (workspace-excluded)
├── docs/06-book/                      # the book: LaTeX sources (the built PDF stays at the root)
├── docs/                           # Workspace documentation (SSOT-organized)
│   ├── INDEX.md                    # Complete documentation index
│   ├── 01-getting-started/         # Flashing, recovery, safety procedures
│   ├── 02-architecture/            # Radio, HAL, identifier scheme, terminology
│   ├── 03-development/             # STATUS, PLAN, BACKLOG, LOG, CI/CD
│   ├── 04-reference/               # Bootloader/radio/hardware research
│   └── 99-archive/                 # Historical/resolved documents
├── scripts/                        # Build and flashing scripts
├── .archive/                       # Timestamped documentation backups
├── HANDOFF.md                      # Comprehensive project handoff
├── CHANGELOG.md                    # Version history
└── CLAUDE.md                       # This file
```

## Current Status

### Phase P - Preparation (Complete)
- Research on existing Rust support for EFR32 family (no Series 2 support found)
- EFR32MG24 MCU specification analysis (Cortex-M33, memory, peripherals)
- Cargo workspace created (PAC + HAL + radio + Bluetooth + BSP)
- XIAO MG24 hardware identified (EFR32MG24B220F1536IM48-B)
- Silicon Labs Gecko Platform DFP pack obtained (2025.6.2), 41 SVD files extracted
- B220 PAC generated with svd2rust v0.37.1 (`--locked`): 138,448 lines, 133 peripherals

### Phase A - Essential Peripherals (Complete)

**PAC (Peripheral Access Crate)**:
- Generated from B220 SVD file
- 138,448 lines of Rust code (14 MB source)
- 133 peripherals accessible
- Compiles in ~2.6 minutes
- Output: 112 MB .rlib

**HAL Phase A Peripherals** (hardware register access):
1. **GPIO (A1)** - Complete
   - Hardware register manipulation (MODEL/MODEH, DOUT, DIN)
   - Type-safe pin modes (compile-time enforcement)
   - Drive strength / pull resistor configuration
   - embedded-hal v1.0 OutputPin/InputPin traits
   - GPIO clock enable via CMU

2. **CMU (A2)** - Complete
   - HFXO/HFRCO/LFXO/LFRCO configuration
   - SYSCLKCTRL register access
   - Peripheral consumption pattern
   - FrozenClocks for frequency tracking
   - Critical section protection

3. **Delay (A3)** - Complete
   - SysTick-based blocking delays (ms/us/ns)
   - embedded-hal v1.0 DelayNs trait
   - Integration with CMU clock frequencies

### Phase B - Communication Peripherals (Complete)

4. **USART0 (B1)** - Complete
   - Hardware register access (CTRL, FRAME, CLKDIV, STATUS)
   - Configurable baud rate, parity, stop bits
   - embedded-hal-nb v1.0 Read/Write traits
   - Automatic clock enable via CMU

5. **I2C (B2)** - Complete (I2C0/I2C1)
   - 7-bit addressing, Standard (100 kHz) / Fast (400 kHz) modes
   - Write, read, write-read operations
   - embedded-hal v1.0 I2c trait

6. **SPI (B3)** - Complete (Spi0/Spi1/Spi2)
   - Spi0 = USART0, Spi1 = EUSART0, Spi2 = EUSART1 (all in SPI master mode)
   - All 4 SPI modes (Mode 0-3), MSB-first / LSB-first
   - embedded-hal v1.0 SpiBus trait (all instances)

7. **Timer/PWM (B4)** - Complete (TIMER0-4)
   - 5 timer instances, 3 PWM channels each
   - Edge-aligned and center-aligned PWM
   - Counter modes (up/down/up-down) with automatic prescaler
   - Interrupt support (overflow/compare)
   - embedded-hal PWM trait

### Phase C - Advanced Peripherals (Complete - Stage 1)

8. **ADC (C1)** - Complete (IADC)
   - 12-bit single-shot conversion, configurable reference (VBGR 1.21V, VDD)
   - 6 input channels + ground, timeout-protected, thread-safe

9. **DMA (C2)** - Complete (LDMA)
   - C2-DMA.1: Memory-to-memory transfers (blocking, type-safe channels)
   - C2-DMA.2: Peripheral-to-memory transfers with circular buffer mode
   - C2-DMA.3: Linked descriptors -- a chain of two legs, fetched and run by the controller, measured
   - Deferred: C2-DMA.4 (interrupt-driven async)

10. **EMU (C3)** - Complete
    - EM0-EM4 energy mode transitions, type-safe states, builder config
    - Voltage scaling, BOD, EM4 hibernate

11. **RTC (C4)** - Complete (SYSRTC0)
    - Calendar + counter modes, alarms, 3 capture/compare channels
    - 32.768 kHz LFXO clock source

12. **WDOG (C5)** - Complete (WDOG0)
    - 16 timeout periods, lock mechanism (key 0xABE8)
    - EM1-EM3 support, debug freeze, warning mode

### Phase D0-D1 - Radio Foundation (Complete)

- **D0**: -sys crate template, workspace configuration, xiao-mg24-bsp skeleton
- **D1-RAIL.1**: efr32mg24-rail-sys crate - 3,974 lines of FFI bindings, SHA256 blob
  verification, platform-independent build, Grade A- review

### Phase D2 - Bluetooth 5.3 LE (Complete)

- **efr32mg24-bluetooth-sys**: BGAPI FFI bindings (4,307 lines) + safe blocking API
  (Bluetooth, BleEvent, GATT server, event polling)
- **XiaoBle BSP**: advertiser + GATT server + event system with automatic connection
  management (80% code reduction vs raw FFI)
- **D2-MIC.1**: MSM381ACT001 analog microphone driver (16 kHz audio streaming via LDMA)
- **Examples**: 4 BLE FFI examples + 6 BSP BLE/sensor examples + microphone streaming

### Build Statistics
- Total HAL code: 35 public modules (`pub mod` in `src/lib.rs`). The README is one per **crate**, generated
  by `scripts/gen-crate-readme.py` and checked by the gate -- not one per module.
- HAL examples: 41, named after the peripheral they demonstrate (`hal_i2c_recovery`, `hal_dma_stop`, ...). The
  numbered `00_recovery`..`12_wdog` set is gone; the files were renamed when each one started proving something.
- BLE examples: 4 (bluetooth-sys) + 6 (BSP integration)
- BSP examples: 9 (blink variants + BLE + microphone streaming)
- Zero compilation warnings or errors

## Development Guidelines

### Code Style (User Preferences)
- No emojis in code or commit messages
- All modules in src/ must have their own README.md file
- Use mermaid for diagrams
- Keep files around 400 lines (split into submodules if larger)
- Avoid repeating information (single source of truth)

### Commit Messages
- Avoid mentioning Claude in commit messages
- Use conventional commit format

### Documentation Standards
- Module README in src/module_name/README.md for each peripheral
- Status and planning docs in docs/ folders
- Only README.md in root folders (all other docs in docs/)
- Update status docs when completing phases
- Use mermaid diagrams for architecture
- **Always backup documentation before modification** (see backup workflow below)

### Documentation Backup Workflow

**Critical Requirement**: Before modifying any documentation file, create a timestamped backup in `.archive/`:

```bash
# Backup workflow (MUST be done before any documentation modification)
cp docs/PLAN.md .archive/PLAN_$(date +%Y%m%d_%H%M%S).md
# Then proceed with modifications

# For any .md file modification:
cp path/to/file.md .archive/filename_$(date +%Y%m%d_%H%M%S).md
```

**What gets archived**:
- Planning documents (PLAN.md, STATUS.md)
- Module documentation (README.md files when doing major rewrites)
- Project documentation (CLAUDE.md, README.md)
- Changelogs (CHANGELOG.md)

**Archive location**: `.archive/` folder at project root
**Retention policy**: Archives kept indefinitely for history
**Purpose**: Quick rollback capability without git operations

### File Organization
- Files >400 lines should be split into submodules
- Use module folders (e.g., src/gpio/ with mod.rs, types.rs, pin.rs, traits.rs)
- Coordinator module (mod.rs) should be small, mostly re-exports
- Implementation details in separate files

## Key Technical Patterns

### Hardware Register Access
```rust
// Critical section for atomic operations
critical_section::with(|_cs| {
    let gpio = unsafe { &(*crate::pac::GpioS::ptr()) };
    gpio.porta_model().modify(|r, w| unsafe {
        w.bits((r.bits() & !(0xF << (PIN * 4))) | (0x4 << (PIN * 4)))
    });
});
```

### Peripheral Consumption
```rust
pub fn new(cmu: crate::pac::CmuS, config: ClockConfig) -> Self {
    // Takes ownership of CMU peripheral to ensure exclusive access
}
```

### Type-State Pattern (GPIO)
```rust
// Compile-time pin mode enforcement
Pin<PORT, PIN, Input<Pull>> -> Pin<PORT, PIN, Output<DRIVE>>
```

### USART/EUSART Register Differences (SPI)
```rust
// USART (Spi0) - uses CTRL and FRAME registers
usart.ctrl().write(|w| {
    w.sync().set_bit()  // Synchronous mode
        .clkpol().bit(cpol)
        .clkpha().bit(cpha)
});

// EUSART (Spi1/Spi2) - uses CFG0 and CFG2 registers
eusart.cfg0().write(|w| w.sync().sync());  // Different API
eusart.cfg2().write(|w| {
    w.clkpol().bit(cpol)
        .clkpha().bit(cpha)
        .master().set_bit()
});
```

### I2C State Machine Pattern
```rust
// Wait for specific state transitions
while !i2c.state().read().state().is_idle() {}

// Issue commands and wait for completion
i2c.cmd().write(|w| w.start().set_bit());
while i2c.state().read().state().is_idle() {}
```

## PAC Generation (Reference)

### How the PAC Was Generated

The PAC (Peripheral Access Crate) was successfully generated from Silicon Labs official SVD files.

**Critical Steps**:

1. **Obtain SVD Files**:
```bash
# Download Silicon Labs Gecko Platform DFP pack
wget https://www.silabs.com/documents/public/cmsis-packs/SiliconLabs.GeckoPlatform_EFR32MG24_DFP.2025.6.2.pack

# Extract SVD files (41 variants)
unzip SiliconLabs.GeckoPlatform_EFR32MG24_DFP.2025.6.2.pack \
  "SVD/EFR32MG24/*.svd" -d svd/
```

2. **Install svd2rust with --locked** (Critical!):
```bash
# MUST use --locked to pin dependencies
cargo install svd2rust --locked  # v0.37.1
```

**Why --locked is required**: Without it, transitive dependency version conflicts cause proc-macro2 errors that look like SVD file problems but are actually build system issues.

3. **Generate PAC**:
```bash
cd efr32mg2x-pac

# Use correct SVD for hardware (B220 for XIAO MG24 Sense)
svd2rust -i svd/EFR32MG24B220F1536IM48.svd \
         --target cortex-m \
         -o src/

# Format and verify
cargo fmt
cargo build --target thumbv8m.main-none-eabihf
```

**Result**:
- 138,448 lines of Rust code (14 MB)
- 133 peripherals accessible
- Compiles in ~2.6 minutes
- Output: 112 MB .rlib

**Important**: The A020 vs B220 mismatch was a critical discovery. Always verify the exact device variant matches your hardware.

## Common Commands

### Build Commands
```bash
# Check library
cargo check --features rt

# Build all examples
cargo build --examples --features rt --release

# Build specific examples
cargo build --example 03_gpio --features rt --release
cargo build --example 07_timer_pwm --features rt --release
cargo build --example 08_adc --features rt --release
cargo build --example 09_dma --features rt --release

# Flash to device (requires probe-rs)
cargo run --example 08_adc --features rt --release
```

### Development
```bash
# Add new peripheral module
mkdir src/usart
touch src/usart/{mod.rs,types.rs,README.md}

# Check file sizes
find src -name "*.rs" -exec wc -l {} + | sort -n

# Generate docs
cargo doc --no-deps --features rt --open
```

## MCU Specifications

**EFR32MG24B220F1536IM48-B** (XIAO MG24 Sense):
- ARM Cortex-M33 @ 78 MHz with FPU and TrustZone-M
- 1536 KB Flash memory
- 256 KB RAM
- 48-pin package (IM48)
- B-series (high-power radio variant)
- 2.4 GHz radio (Bluetooth 5.3, Zigbee, Thread, Matter)
- Hardware crypto acceleration

**Rust Target**: `thumbv8m.main-none-eabihf`

## Phase D2 Completion Summary

**Bluetooth 5.3 LE Integration Completed**:

1. **efr32mg24-rail-sys (D1-RAIL.1)**:
   - 3,974 lines of auto-generated Rust FFI bindings from RAIL C headers
   - Platform-independent build (macOS/Linux/Windows)
   - SHA256 blob integrity verification
   - Graceful degradation (compiles without blobs for development)
   - Grade A- review

2. **efr32mg24-bluetooth-sys (D2-BLE.2)**:
   - 4,307 lines of BGAPI FFI bindings + safe blocking API
   - `blocking` module: Bluetooth, BleEvent, GATT server, event polling
   - `ffi` module: raw unsafe BGAPI bindings for advanced users
   - 4 BLE FFI examples (beacon, advertiser, GATT heart rate, custom service)

3. **XiaoBle BSP (D2-BLE.3)**:
   - Advertiser + GATT server + event system
   - Automatic connection management
   - Safe BLE wrapper: 80% code reduction vs raw FFI
   - 6 BSP BLE/sensor examples + microphone streaming

4. **DMA Stage 2 (C2-DMA.2)**:
   - LDMA peripheral-to-memory transfers with circular buffer mode
   - Enables continuous ADC/IADC capture

5. **Microphone Driver (D2-MIC.1)**:
   - MSM381ACT001 analog microphone driver (373 lines)
   - 16 kHz audio streaming via LDMA

**Key Achievements**:
- All 35 HAL modules have a generated README (checked by the gate)
- All modules follow the multi-file pattern (mod.rs, types.rs, traits.rs, README.md)
- Zero compilation warnings or errors
- 41 HAL examples + 4 BLE FFI examples + 9 BSP examples
- Production-grade: SAFETY comments, critical sections, timeout protection
- Radio foundation enables BLE, Zigbee, Thread, Matter

## Known Issues & Limitations

### Current Limitations
1. **GPIO**: external interrupts are implemented and measured (A1-GPIO.2, 2026-11-27): `src/extint/mod.rs` gives the two
   handlers, `Board::count_edges` hands out a pin, and the record is
   `gpioirq: n=8 if=0x8 cnt=8 off=0 dis=0 msk=0` on two boots. What the measurement established: `IEN` is a per-pin gate
   *ahead* of the vector (arming `EXTIRISE`/`EXTIFALL` and unmasking the NVIC is not enough), the flag latches but
   nothing counts without a handler, the odd/even vector split is by pin parity, and a handler must clear every flag of
   its parity or the vector re-enters for ever (`docs/04-reference/GPIO-INTERRUPT-2026-11-27.md`)
2. **USART/EUSART**: `USART0`, `EUSART0` and `EUSART1` are all driven and measured (`hal_usart_link`,
   `hal_eusart_loopback`, `hal_eusart1_loopback`). `EUSART1` needed the driver turned into a macro over both
   instances, and it taught that `CFG0.LOOPBK` closes through the receiver's pad path: an unrouted block sends its
   bytes into nothing.
3. **I2C**: Only master mode (slave mode not implemented)
4. **SPI**: Only master mode, blocking operations only
5. **DMA**: Stages 1-3 complete; interrupt-driven async (Stage 4) deferred. Linked descriptors are measured: the
   head descriptor's link word names a second descriptor in RAM, and that descriptor needs `STRUCTREQ` (bit 3) -- the
   channel's own `CTRL` will not store the bit, so a descriptor held in channel registers is fetched and never runs.
   The record is `dmalink: ok=1 d1=8 d2=8 s2=1 lk=0x0 cto=1 c1=8 c2=0 c1r=1 clk=0x0`
   (`docs/04-reference/DMA-LINKED-2026-11-27.md`)
6. **Async**: `embedded_hal_async::i2c::I2c` is implemented and measured on the board (`WHO_AM_I = 0x6a` with no
   help from the blocking path); an Embassy time driver and executor on the SYSRTC are proven (B9). The wait now
   **sleeps**: one `IEN` bit armed per wait, `on_interrupt()` disarms before it clears — the order that turns 44 647 591
   handler entries into 6 — and the record is `i2c-async: who=0x6a pending=23 irq=12 wfi=12` over two transactions,
   three boots identical. The earlier version self-woke and never let the core sleep
   (`docs/04-reference/ASYNC-I2C-INTERRUPT-2026-11-27.md`).
7. **Testing**: The board is on the bench and most claims here carry a recorded mailbox line. What has no hardware
   proof is named as such in `docs/04-reference/` -- see `I2C-RECOVERY-STATE.md`, `IMU-FIFO-MEASURED.md`,
   `SYSRTC-OWNERSHIP.md`.
8. **ACMP0**: the analog comparator is implemented and measured (2026-11-27) -- `src/acmp/mod.rs`, with the internal
   ladder against an internal reference and no wire: `acmp0` is handed out by the board and the record carries the two
   ladder levels and the off control (`docs/04-reference/ACMP-2026-11-27.md`).
9. **AES (RADIOAES)**: AES-128 ECB is implemented and measured (2026-11-27) -- `src/aes/mod.rs` drives the BA411E
   engine through descriptor chains (fetcher key -> mode -> payload, pusher to the caller's buffer). The record is
   `aes: ok=1 n=4 ct=69c4e0d86a7b0430d8cdb78070b4c55a c2=3ad77bb40d7a3660a89ecaf32466ef97 pt=00112233445566778899aabbccddeeff
   f0=0x0 f1=0x12 st=0x0 hw=0x05030127`, byte-identical on three boots, and a control image with bit 0 of the key
   flipped produced a ciphertext that matches OpenSSL's. `STATUS.SOFTRSTBSY` is set at reset and never clears, so the
   driver does not attempt a soft reset (`docs/04-reference/AES-KAT-2026-11-27.md`).
10. **Radio**: RAIL/Bluetooth bindings require Silicon Labs binary blobs (MSLA licensing)

### Future Work
1. **Phase D3**: Zigbee 3.0 protocol stack integration
2. **Phase D4**: Thread/Matter support
3. **Phase E**: Security features (AES, SHA, Secure Vault)
4. **C2-DMA.3/4**: Linked descriptors and interrupt-driven async DMA
5. **C6-Test**: Hardware validation on XIAO MG24 Sense
6. ~~Embassy async runtime integration~~ -- done, B9

## Resources

**Official Documentation**:
- [EFR32MG24 Reference Manual](https://www.silabs.com/documents/public/reference-manuals/efr32xg24-rm.pdf)
- [EFR32MG24 Datasheet](https://www.silabs.com/documents/public/data-sheets/efr32mg24-datasheet.pdf)

**Rust Resources**:
- [Embedded Rust Book](https://docs.rust-embedded.org/book/)
- [embedded-hal Documentation](https://docs.rs/embedded-hal/)
- [cortex-m Documentation](https://docs.rs/cortex-m/)

**Repository References**:
- [stm32-rs](https://github.com/stm32-rs/stm32-rs) - Similar project organization
- [nrf-rs](https://github.com/nrf-rs/nrf-hal) - Excellent HAL example
- [efm32-rs](https://github.com/efm32-rs) - EFM32 Series 0/1 (legacy)

## Success Metrics

**Phase A - Essential Peripherals** (Complete):
- [x] GPIO hardware register access working
- [x] CMU clock configuration working
- [x] Delay implementation integrated
- [x] embedded-hal v1.0 traits implemented for GPIO/Delay

**Phase B - Communication Peripherals** (Complete):
- [x] USART0, I2C0/I2C1, SPI0/SPI1/SPI2, TIMER0-4 all production-ready
- [x] All communication peripherals have embedded-hal v1.0 traits
- [x] All modules have comprehensive README documentation

**Phase C - Advanced Peripherals** (Complete - Stage 1):
- [x] ADC, DMA (Stages 1-3), EMU, RTC, WDOG all production-ready
- [x] HAL examples (all build successfully)
- [ ] DMA Stage 4 (interrupt-driven async) deferred

**Phase D0-D2 - Radio + Bluetooth** (Complete):
- [x] RAIL FFI bindings (efr32mg24-rail-sys)
- [x] Bluetooth 5.3 LE stack (efr32mg24-bluetooth-sys)
- [x] XiaoBle BSP with safe BLE wrapper
- [x] Microphone driver with LDMA streaming
- [x] 10+ BLE/BSP examples

**Long Term Goals**:
- [x] Published to crates.io — **`efr32mg2x-pac` (0.1.1) only.** `efr32mg2x-hal` was withdrawn from the registry and is
      not published; the assessment and the checklist for publishing it are in
      `docs/04-reference/HAL-MATURITY-2026-11-25.md`. The radio, the board BSPs and the helper libraries are not
      published: the radio carries vendor binaries and needs the build-time fetch first.
- [x] Hardware tested on XIAO MG24 Sense — BLE read by a phone, the BME680 published as a standard service, the blink
      measured at 1.02 Hz, `hal_env_display` showing T/P/RH on the OLED
- [ ] Phase D3: Zigbee 3.0 integration
- [ ] Phase D4: Thread/Matter support
- [x] Phase E: AES-128 ECB on the RADIOAES block, measured against FIPS-197 C.1 and NIST SP 800-38A F.1.1, with a
      control image whose one-bit key change was checked against OpenSSL on the host
- [ ] Phase E, the rest: SHA, ECDSA/ECDH, Secure Vault key storage
- [x] Embassy async support (B9: driver, executor and the 32-bit wrap, all measured)
- [ ] Community contributors

## Before publishing anything

`cargo publish --dry-run` compiles the package and never reads it. That is how `efr32mg2x-hal 0.1.0` reached crates.io
announcing "USART complete, I2C/SPI/Timers next" with all three implemented, and linking a `docs/PHASE2_PLAN.md` that
does not exist. Read the README and the `docs/` that ship inside the package, then run
`python3 scripts/check-publishable.py` — it is also in the gate. A published version cannot be edited, only superseded.

## Contact & Repository

**Author**: Marcelo Correa <mvcorrea+github@gmail.com>
**Repository**: https://github.com/bitscrafts/EFR32MG2X-RS
**License**: MIT OR Apache-2.0

---

**Last Updated**: 2026-11-27
**Current Phase**: Phase D2 on hardware -- radio and GATT verified, BME680 on a phone; D2f pairing and D2g gas open
**Current Status**: 35 HAL modules + RAIL FFI + Bluetooth stack + XiaoBle BSP + microphone driver
**Next Milestone**: Phase D3 (Zigbee 3.0) or Phase E (Application Development)

## Commit discipline -- one commit in flight, and never `git add -A`

Measured 2026-11-29: three commits in a row reported "nothing to commit" because `git add -A` in an earlier commit had
already staged the work, so the second commit's message described a different set of files than it carried; `ff1b935` ends
up holding the `bus` and `dma` splits, `pin/traits.rs`, four templates, a new check and its gate step, while its message
talks about two of them.

- **One commit at a time.** A gate reads the tree; a second commit started while the first gate runs commits whatever the
  first one left staged, and the two messages become guesses.
- **Stage by path.** `git add crates/... scripts/... docs/...` names what the message is about. `git add -A` cannot be
  verified against the message, so it silently widens the commit.
- **No `-F <file>` from an earlier commit.** A message file that already exists makes `commit -F file || commit -m "..."`
  take the first branch, and the wrong text lands with a green gate.
- Before pushing, read `git show --stat HEAD` and check that the file list matches the message. If it does not, the commit
  is wrong even though the gate is green.
