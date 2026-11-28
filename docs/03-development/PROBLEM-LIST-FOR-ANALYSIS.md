# The problem list — open, and waiting for an analysis run

**Updated**: 2026-11-28
**Status**: living document. Every entry is open unless the row says otherwise.
**Purpose**: a single list of what is wrong or unproven in this repository, kept for an outside analysis pass
(the operator decides when that pass runs; nothing here is dispatched on its own).

A closed entry leaves this list and goes to `PRODUCTION-READY-QUEUE.md`, where the work and the evidence live. This
file is the *problem* view: what a reader should look at, why it matters, what has been measured, and what would
settle it. Where a claim is unproven it says so.

---

## P1 — A `Copy` converter can skip the ADC claim table

- **Severity**: major (silent).
- **What**: `Adc`'s converter handle derives `Copy`. The peripheral claim (F10) stops a *second hand-out*, but a copy
  of a handle that was handed out legitimately is beyond it, so two owners of the IADC's configuration can exist and
  the last writer wins. Same class as R14 for pins, one level up.
- **Measured**: the claim table itself is host-tested; the `Copy` escape is not covered by anything.
- **Would settle it**: remove `Copy` (keep `Clone` out too), which forces the caller to pass `&mut`; a host test that a
  converter cannot be duplicated; then the IADC examples re-run on the board unchanged.

## P2 — GPIO mode and edge writes are read-modify-write

- **Severity**: major (only under interrupt preemption).
- **What**: `MODEH`/`MODEL`/`EXTIRISE`/`EXTIFALL` are written with `modify`, so a second writer between the read and
  the write loses the first one's field. The alias windows (`+0x1000` set, `+0x2000` clear) cannot help: a four-bit
  mode field cannot be written with whole-bit sets and clears.
- **Measured**: the `DOUT` window is measured (`pac_gpio_alias`); the mode path is not.
- **Would settle it**: either a critical section around every mode write (measurable: two writers on two pins, one
  interrupt), or per-port ownership so two writers cannot exist. The second is the answer this crate prefers.

## P3 — The PCNT handshake waits on a bit that never clears

- **Severity**: major (costs 2 000 000 spins per handshake, buys nothing, and hides what it should protect).
- **What**: `sync()` polls `SYNCBUSY` before and after every `EN`/`CTRL`/`CMD`/`TOP` write, with a 2 000 000-spin bound.
  `sync_timeouts()` counts 14 of them in a run that passes: the predicate never succeeds, and the write that follows is
  the one that does the work.
- **Measured**: `pcnt: ch=3 ... ok=25000 bad=50000 e=200 of=0 ... sync_to=14` — PASS, with 14 timeouts.
- **Would settle it**: read `SYNCBUSY` either side of each of the four writes, for both clock branches (the ULFRCO
  branch leaves `SYNCBUSY.CMD = 0x2` set), and say which bits fall and how long they take. Then the wait becomes a
  wait on something that happens -- or it is deleted, with the measurement as the reason.

## P4 — The ACMP cannot wake the part, and nothing measures a wake anyway

- **Severity**: major (a comparator that cannot wake is a comparator a product cannot use for its purpose).
- **What**: `acmp` exposes `IF`/`IEN` in its module doc but no method arms a wake-up, and no instrument proves the
  comparator ever woke a sleeping core.
- **Blocking**: the comparator's input has to change *while the core is asleep*. This bench has no wire on the ACMP
  input, so a crossing cannot be produced without one.
- **Would settle it**: a jumper (or the internal ladder driven by a PRS channel), then an instrument that enters EM2
  and leaves only on the comparator's flag -- with the control that does not arm it and stays down.

## P5 — Something wakes the part when nothing is armed (EM2/R26)

- **Severity**: unknown, and that is the problem: every wake-up claim in the crate rests on the answer.
- **What**: `hal_em2_door` records the sleep with the SYSRTC compare armed (`slept=1`, 4002 ticks) **and** with it
  disarmed (`480 758` ticks, `em2=1`). So the instrument cannot tell which source woke the core, and something in the
  image does so unrequested.
- **Measured**: both records in `docs/04-reference/EM2-WAKE-2026-11-28.md`.
- **Candidates, in exclusion order**: a `GRP0_IF` pending when the vector is unmasked; the SYSRTC overflow left armed;
  the debugger (`EM2DBGEN = 1` keeps the DAP alive and the DAP is a source); a sticky flag from the previous image.
- **Would settle it**: read `GRP0_IF`/`GRP0_IEN` either side of the sleep; clear the flag first and prove the part
  stays asleep until reset.

## P6 — Two drivers for one SYSRTC — **resolved 2026-11-28**, kept for review

- **Severity**: was major.
- **What it was**: the claim table gives one `Slot::Sysrtc`, but the driver is reachable through `Board::sysrtc()` and
  through a set of free functions (`now_wide_global`, `schedule_at_global`, `acknowledge_compare_interrupt`) that exist
  for the async time driver, which has nowhere to keep a handle.
- **What was found**: the globals were gated on the counter having been taken in two of three; the third
  (`acknowledge_compare_interrupt`) built its own `steal()` view with no gate and could clear a flag for a program that
  never took the counter. It returns early now, and the module documents the split: one owner of the configuration, a
  read/schedule/acknowledge path for the executor that can move nothing but the compare.
- **For the analysis run**: the remaining question is whether "one handle + a global compare" is the right shape at
  all, or whether the executor should be handed a token instead. That is a design opinion worth an outside read; the
  defect (a gate that was not there) is closed, and `sysrtcsync` still measures what it did.

## P7 — Unmangled globals with generic names — **the library half resolved 2026-11-28**

- **Severity**: was major (a symbol collision in the product).
- **What was found**: the review pointed at examples defining interrupt vectors; the actual defect was five
  `#[no_mangle]` **statics in the library** (`i2c/async_impl.rs`) named `WAITS_TXBL`, `WAITS_TXC`, `LAST_STATUS`,
  `LAST_IF`, `LAST_WAIT` -- SWD diagnostics compiled into every product, under names any program might use.
- **What was done**: prefixed `HAL_I2C0_`, with `scripts/check-no-mangle-names.sh` in the gate (self-tested) refusing
  any unprefixed `#[no_mangle]` in the HAL.
- **Still open for the analysis run**: (a) the counters should be behind a `diagnostics` feature, not compiled into a
  release product; (b) the examples still define vectors named `SYSRTC_APP_IRQHandler` and the GPIO pair by convention,
  and nothing states the rule that a *product* owns its vectors and a crate only exposes service functions. That rule
  needs writing before the ACMP wake (P4) can be measured with two images.

## P8 — The HAL is a BSP — **rule stated 2026-11-28; the code still disobeys it**

- **Severity**: major, and it is the one the operator named directly: *«o hal nao é um BSP»*.
- **What**: `crates/efr32mg2x-hal/src/board.rs` — 1647 lines, 57 public methods — documents itself as "Everything an
  application needs from the XIAO MG24 Sense + Expansion Base" and names board pads. The HAL source mentions `XIAO`,
  `D10`, `PA8`, `PA9`, `PC9` 31 times. The board crate that should own all of it (`xiao-mg24-bsp`, 178 lines) is a
  facade over it.
- **Why it matters beyond tidiness**: the only entry point is `Board::take()`, which takes the PAC singleton, so a
  product with its own board — or an RTIC/Embassy app — cannot use the chip crate without giving the singleton up.
  Board facts and chip facts are indistinguishable to a reader.
- **Plan**: `docs/02-architecture/HAL-IS-NOT-A-BSP.md` — what stays (claim table, `Handout`, clock gating, driver
  constructors) and what moves (pad names, defaults, the façade, `Board::take`), in four steps, each measurable, the
  last one a move rather than a rewrite.
- **For the analysis run**: whether the `Handout`/claim shape is right for a chip crate at all, or whether ownership
  should be carried by the peripheral value (moved into the driver) with the claim as a compatibility bridge.

## P14 — Where the parts live: three layers, an agnostic base, and a standard pinout

- **Status**: **decision in progress**, discussed with the operator on 2026-11-28. Nothing implemented, nothing moved.
  This entry is the record of the conversation so the analysis pass has the constraints and the options, not a summary
  of one side of them.
- **Severity**: architectural. It decides where five drivers live and what each crate is allowed to know.

### The constraints the operator stated

1. **The HAL is not a BSP** (*«o hal nao é um BSP»*). The chip crate may know a peripheral, a register, a clock tree and
   a claim; it may not know a product.
2. **The parts are concentrated in the BSP layer** (*«aceito que todos os perifericos estejam concentrados na versao do
   bsp»*) — the buzzers, the microphone, the RTC, the display, the IMU.
3. **The expansion base must be agnostic** (*«a expansion base tem de ser 'agnostica' pois pode levar modulos que nao
   seja o mg24, como um esp32 ou nrf52»*).
4. **The XIAO pinout is standard** (*«penso que o xiao tenha uma pinagem padrao»*) — and it is: every XIAO module shares
   the same 14 pads, named `D0..D10`, `3V3`, `GND`, `5V`. That is why the base can carry any of them.

### The state of the code, measured

| what | where it is today | which constraint it breaks |
|---|---|---|
| `buzzer.rs` | HAL | 1 — a piezo on a board pad |
| `microphone.rs` (529 lines, PC9 hard-coded) | HAL | 1 — the MSM381ACT001 of one board |
| `display/ssd1306.rs` | HAL | 1 — a part with a datasheet |
| `sensors/bme68x.rs`, `sensors/lsm6ds3trc.rs` | HAL | 1 — parts, one of them only on Sense |
| `rtc/pcf8563.rs` | HAL | 1 — a calendar chip on the expansion base |
| `rtc/` (SYSRTC) | HAL | none — that one is silicon and stays |
| `Board` (1647 lines, 57 `pub fn`, names pads 31 times) | HAL | 1 — see P8 |
| `xiao-expansion-base-bsp` | exposes `oled`, `rtc`, `environment`, `buzzer`, **`imu`, `microphone`** | 2 and 3 — it exposes parts that belong to the *module*, and it reaches into HAL types for all of them |
| `xiao-mg24-bsp` | `sense = []`, an empty feature; 8 examples require it | the variant label does nothing: the part drivers compile for every product |
| the parts' mapping table (`D2=PC02`, `D3=PC03`, `D8=PA03`, ...) | `docs/03-development/EXPANSION-BOARD-STATUS-2026-11-11.md`, prose | the knowledge exists but no crate owns it |

### The candidate design (offered, not decided)

Three layers:

- **HAL** — silicon only: IADC, LDMA, I2C, TIMER, USART, SYSRTC, GPIO, plus the primitives the parts need (continuous
  IADC + circular LDMA, PWM, an `I2cBus`). Never a part.
- **module BSP** (`xiao-mg24-bsp`, and a future `xiao-esp32-bsp`) — the `D`-to-pad table, the module's own parts behind
  variant features (`sense` for the MSM381 and the LSM6DS3TR-C), and the glue that wires the base to its pads.
- **base BSP** (`expansion-base-bsp`, name without "xiao") — the parts the base carries (SSD1306, PCF8563, BME680,
  buzzer, microSD, three Grove connectors), written in **`D`-numbers and `embedded-hal` traits**, taking its buses and
  pins as **parameters** so it compiles beside any module.

The consequences that follow and are worth an outside read:

- **There is no inheritance in the base.** With an agnostic base the product composes module + base, and the mic/IMU
  stay on the module object. (`module.imu()` beside `base.oled()`.)
- **No `Module` trait of our own** is proposed: `embedded-hal` is the agnostic vocabulary, and a trait would be an
  invention for a problem already solved. The `D`-to-pad table lives as a constructor in each module's crate.
- **The base's `probe()`/`complete()`** become the union of what responded — it must ask the module what it has rather
  than assume the Sense variant.
- **One `take()`, one claim table.** The base takes the module; it does not take the peripherals a second time.

### The questions for the analysis pass

1. Is "parameters, no trait" right, or does the agnostic base need a vocabulary crate (a `xiao-pinout` with `D0..D10`)
   shared by the base and every module?
2. Do the part drivers live **inside** the BSP crates, or behind them in component crates the BSPs re-export? The
   argument for inside is that a component layer only proves itself with a second consumer; the argument for separate is
   the ESP32 will want the same SSD1306 on a different bus.
3. Should `sense` be a feature of the module crate that *removes* the code, or a runtime probe only? (Today it is an
   empty feature — a label with no effect.)
4. Where does the variant matrix belong so a product cannot silently pick a combination that does not exist (MG24
   normal + `base`, wanting an IMU)?

