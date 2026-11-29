# The problem list — open, and waiting for an analysis run

**Updated**: 2026-11-28
**Status**: living document. Every entry is open unless the row says otherwise.
**Purpose**: a single list of what is wrong or unproven in this repository, kept for an outside analysis pass
(the operator decides when that pass runs; nothing here is dispatched on its own).

A closed entry leaves this list and goes to `PRODUCTION-READY-QUEUE.md`, where the work and the evidence live. This
file is the *problem* view: what a reader should look at, why it matters, what has been measured, and what would
settle it. Where a claim is unproven it says so.

---

## P1 — A `Copy` converter can skip the ADC claim table — **CLOSED 2026-11-28**

- **Severity**: major (silent).
- **What**: `Adc`'s converter handle derives `Copy`. The peripheral claim (F10) stops a *second hand-out*, but a copy
  of a handle that was handed out legitimately is beyond it, so two owners of the IADC's configuration can exist and
  the last writer wins. Same class as R14 for pins, one level up.
- **Measured**: the claim table itself is host-tested; the `Copy` escape is not covered by anything.
- **Would settle it**: remove `Copy` (keep `Clone` out too), which forces the caller to pass `&mut`; a host test that a
  converter cannot be duplicated; then the IADC examples re-run on the board unchanged.

- **Closed how**: `microphone::Converter` no longer derives `Clone` or `Copy`; it is moved
  into `microphone()`, which is what that signature always meant. Nothing else in the tree changed: the examples
  compiled as they were, which says the copy was never used for anything but a convenience.
  The instrument is `scripts/check-handles-are-unique.sh`, now in the gate: it finds the **shape** (a public struct
  holding a `pac` block, with `Copy` or `Clone` in its derive) rather than the name, and its control is the old file --
  `git show 0d27beb:.../microphone.rs` fed to the script still reports `Converter`, while the tree passes.
  It found a second case nothing had looked at, `clock::Clocks`, which is a read-only snapshot: allowed explicitly in
  the script with the reason, and the allowlist fails if it ever stops matching, so it cannot rot into silence.

## P2 — GPIO mode and edge writes are read-modify-write — **CLOSED 2026-11-28**

- **Severity**: major (only under interrupt preemption).
- **What**: `MODEH`/`MODEL`/`EXTIRISE`/`EXTIFALL` are written with `modify`, so a second writer between the read and
  the write loses the first one's field. The alias windows (`+0x1000` set, `+0x2000` clear) cannot help: a four-bit
  mode field cannot be written with whole-bit sets and clears.
- **Measured**: the `DOUT` window is measured (`pac_gpio_alias`); the mode path is not.
- **Closed how**: the claim table makes the *handles* unique, and that was the gap -- it says nothing about a register
  two handles share. `MODEH` is one word for eight pins and `EXTIPINSELl`/`EXTIRISE`/`EXTIFALL` are one word for every
  channel, so two pins on one port can still lose each other's field to an interrupt taken between the read and the
  write. Both sites are inside `critical_section::with` now: the mode write in `set_mode`, and the six writes of
  `EdgeWatch::bind` as one section -- half a binding is a channel armed for the wrong pin.
  `toggle` and `set` already did this; the two writes that configure a pin were the ones that did not, which is the
  usual shape of this defect: the code that moves a pin was read, the code that decides what the pin *is* was not.
  **What is not proven**: no instrument on this bench interleaves two contexts inside those registers, so atomicity here
  is an argument from the code, not a measurement. What was measured is that the paths still work after the change:
  `gpioirq: n=8 if=0x00000008 cnt=8 off=0 dis=0 msk=0 odd=8 even=0 pin0=8 p0odd=0 p0even=8 sel=0x00002000 isel=0x00003000`
  (PASS), and 110 host tests + every example build.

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

- **Severity**: major, and it is the one the operator named directly: *«o hal nao é um BSP»*.  <!-- language-ok: English loanword, façade -->
- **What**: `crates/efr32mg2x-hal/src/board/mod.rs` — 1647 lines, 57 public methods — documents itself as "Everything an
  application needs from the XIAO MG24 Sense + Expansion Base" and names board pads. The HAL source mentions `XIAO`,
  `D10`, `PA8`, `PA9`, `PC9` 31 times. The board crate that should own all of it (`xiao-mg24-bsp`, 178 lines) is a
  facade over it.
- **Why it matters beyond tidiness**: the only entry point is `Board::take()`, which takes the PAC singleton, so a
  product with its own board — or an RTIC/Embassy app — cannot use the chip crate without giving the singleton up.
  Board facts and chip facts are indistinguishable to a reader.
- **Plan**: `docs/02-architecture/HAL-IS-NOT-A-BSP.md` — what stays (claim table, `Handout`, clock gating, driver
  constructors) and what moves (pad names, defaults, the façade, `Board::take`), in four steps, each measurable, the  <!-- language-ok: English loanword, façade -->
  last one a move rather than a rewrite.
- **For the analysis run**: whether the `Handout`/claim shape is right for a chip crate at all, or whether ownership
  should be carried by the peripheral value (moved into the driver) with the claim as a compatibility bridge.

## P9 — False or stale SAFETY notes — **scope measured 2026-11-28, not closed**

- **Severity**: major (a SAFETY note that is wrong teaches the next reader the wrong thing).
- **What**: at least one was found during this work -- `pin.rs` claimed `DOUT` had no atomic window, which is a claim
  about the SVD presented as a claim about the silicon, and the silicon has the window (`p=1 s=1 c=1 n=1`). The audit
  that produced this list did not re-read every note.
- **Scope measured 2026-11-28**: **292** `// SAFETY:` notes in the HAL; **70** of them assert something a reader
  could check (a reset word, an address, an exclusivity argument, a hardware guarantee) rather than restating the code.
  The remaining 222 are of the "`&mut` is exclusive" kind and are true by construction.
- **One verified against its own cited source, one already known wrong**: the `acmp` note claims `CFG`'s reset word is
  `0x0000_0004` (`BIAS = 4`) and cites `_ACMP_CFG_RESETVALUE`; the SVD that ships in this tree
  (`crates/efr32mg2x-pac/svd/EFR32MG24B220F1536IM48.svd`) says `ACMP0_S.CFG resetValue = 0x00000004`. It matches. The
  note known to be wrong is the `DOUT` atomic-window one, refuted by measurement and fixed earlier the same day.
- **Would settle it, and what is not built**: the SVD is in the tree, so the 70 notes that quote a hex word next to a
  register name could be checked mechanically -- extract the pair, look up `resetValue`, fail on a mismatch. That
  verifier does not exist yet; until it does, this row is a sample and says so rather than claiming a sweep.

## P10 — The front page and the module READMEs are partly untrue

- **Severity**: minor each, major in aggregate: a stranger's first five minutes.
- **What**: the README's tables and the LDMA/microphone claims have drifted; some module documentation describes paths
  that were never measured. `USABILITY-BASELINE-2026-11-28.md` measures the shape (1 of 1 README example compiles,
  53 of 466 functions documented with an example, 3 of 17 error types printable).
- **Would settle it**: regenerate, then re-measure the baseline and put the new numbers in the same file.

## P11 — 14 of 17 error types cannot be printed

- **Severity**: minor individually; the aggregate is why an embedded product debugs badly.
- **What**: most `Error` enums have no `Display` and no `defmt::Format`, so a product cannot log why a driver refused.
- **Would settle it**: `defmt::Format` behind the existing feature, `Display` always, and a test that every public
  error type implements both.

## P12 — The gate reports N failures for one broken library

- **Severity**: process, not code -- but it cost two rounds today.
- **What**: a single missing method in `adc/mod.rs` produced seventeen "examples do not build" rows in one gate report,
  and on another run a `fifodata` typo listed every HAL example. The signal is there and the noise is not separated.
- **Would settle it**: the gate reports a library compile failure once, and only enumerates example failures when the
  library built.

## P13 — Unproven claims carried forward from earlier work

- **Severity**: honesty, not code.
- **What**: these are recorded as unverified in the queue and should be re-checked or removed:
  - `measured=960` in `hal_timer_instances` attributed to probe latency;
  - `libraries/gpcrc-core` described as an oracle rather than a second implementation;
  - the six warnings in `apps/dosimeter-ble` claimed to be pre-existing (never bisected).
- **Would settle it**: one instrument or bisection each, or the claim deleted.

## P14 — Where the parts live: three layers, an agnostic base, and a standard pinout

- **Status**: **decision in progress**, discussed with the operator on 2026-11-28. Nothing implemented, nothing moved.
  This entry is the record of the conversation so the analysis pass has the constraints and the options, not a summary
  of one side of them.
- **Severity**: architectural. It decides where five drivers live and what each crate is allowed to know.

### The constraints the operator stated

1. **The HAL is not a BSP** (*«o hal nao é um BSP»*). The chip crate may know a peripheral, a register, a clock tree and  <!-- language-ok: English loanword, façade -->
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

## P15 — A binary in this workspace cannot link without a critical-section provider — **CLOSED 2026-11-28**

- **Severity**: major for whoever builds it; it is a link error, so at least it is loud.
- **What**: `cargo build --example bt_version` in `crates/efr32mg24-bluetooth-sys` fails with
  `rust-lld: error: undefined symbol: _critical_section_1_0_acquire`, referenced from
  `critical-section-1.2.0/src/lib.rs:202` in the example's `main`.
- **Why it is on this list rather than fixed**: the tree is otherwise green and the gate passes, which means the gate
  builds that crate by a different route than the one that fails -- a manual `cargo build --examples` is not the gate's
  invocation, and concluding from it would be the parity mistake this workspace has already paid for. The same defect
  was found and fixed in the README snippet on 2026-11-28 (the library does not choose a provider; the application
  does), and the fix is the same here: the example's dependency set needs `critical-section-single-core`.
- **Closed how**: the two `-sys` crates that ship firmware examples had `cortex-m = "0.7"` in their dev-dependencies
  without the provider feature; both carry `critical-section-single-core` now, and both link. Then the question the entry
  asked -- *which invocation does the gate use* -- answered itself: **none**. `scripts/check-examples-build.sh` has
  existed since 2026-11-15 and was called by no script in the tree, so it compiled 138 examples for nobody while the gate
  stayed green past two broken crates. It is in the gate now, and the first run after wiring it says
  `VERDICT: PASS (138 example(s) build, across 9 crate(s))` -- which is the first time that sentence has been true.
  The lesson is the workspace's own: a check that nothing runs is a comment with a shebang.

## P16 — The HAL's source tree is organised by accident

- **Status**: measured 2026-11-28, operator's words *«estou notando que o hal esta mal organizado!!!!»*. Nothing moved.
- **Severity**: major for a reader, and it compounds P8 and P14 — the same five categories are interleaved in one
  directory, so "is this the chip or the board" is answered by a file's name rather than by where it lives.

### The inventory, measured

| module | lines | shape | what it is |
|---|---|---|---|
| `cores/` | 3458 | directory, **no README** | claim tables, the timer planner, host-tested pure logic |
| `board.rs` | 1647 | loose file | a BSP |
| `dma/` | 1501 | directory | chip peripheral, and the largest single driver |
| `i2c/` `spi/` `clock/` `timer/` `wdog/` `rtc/` `usart/` `adc/` `emu/` `eusart/` `acmp/` `burtc/` `aes/` `delay/` `mvp/` | 917 … 218 | directories | chip peripherals |
| `sensors/` | 503 | directory | two parts (BME68x, LSM6DS3TR-C) |
| `bus/` | 371 | directory | a shared-bus wrapper — infra, not a peripheral |
| `display/` | 234 | directory | a part (SSD1306) |
| `microphone.rs` | 529 | loose file | a part (MSM381ACT001) |
| `buzzer.rs` | — | loose file | a part with no datasheet: PWM on a pad |
| `sysrtc.rs` + `sysrtc/` | — | file + directory with **0 `.rs` lines** | the directory holds only `README.md` |
| `pwm.rs` `prs.rs` `route.rs` `record.rs` `sleep.rs` `pin.rs` `pcnt.rs` `gpcrc.rs` `letimer.rs` `extint.rs` `dwt.rs` `alias.rs` | — | loose files, each with a sibling directory that holds only a README | the same split as `sysrtc` |

### The three symptoms

1. **Two module conventions in one crate.** Some modules keep their code in `foo/` (`dma`, `i2c`, `spi`); others keep it
   in `foo.rs` beside a `foo/` that holds nothing but `README.md` (`sysrtc`, `pwm`, `prs`, `route`, `record`, `sleep`,
   `pin`, `pcnt`, `gpcrc`, `letimer`, `extint`, `dwt`, `alias`). Neither is wrong; having both, decided per module by
   whoever edited last, is.
2. **The most important module is the one outside the pattern.** `cores/` is 3458 lines — the largest thing in the crate
   — and it is the only module without a README, while every peripheral has one.
3. **Five categories at one level**: chip peripherals, parts, the board, infrastructure and pure logic all sit in `src/`
   with no rule. A reader cannot tell from the path what a module is allowed to know.

### The candidate structure (offered, not decided)

```
src/
  lib.rs
  periph/   adc acmp aes burtc dma emu eusart gpcrc i2c letimer mvp pcnt prs spi sysrtc timer usart wdog clock gpio
  infra/    alias route record bus sleep delay dwt extint
  cores/    claim tables, the planner, pure logic -- with a README
  handoff.rs   the refusal type, today buried inside board.rs
```

Leaves the crate: `board.rs`, `buzzer`, `display`, `sensors`, `microphone`, `rtc/pcf8563` (P14).
One rule for the whole crate: **every module is a directory with `mod.rs` and `README.md`**.

Order: document the rule; move the parts and the board out (≈2 800 lines leave the chip crate); normalise the layout;
split `dma` (1501) and `cores` (3458), the two modules over the crate's own ~400–600-line guideline.

### The two options, and their cost

- **(a) `periph/` + `infra/` + `cores/`** — arranges the crate, touches every `use` path in the crate and the re-exports
  in `lib.rs`. One large mechanical commit, one bisect step lost.
- **(b) peripherals stay at the root, only `infra/` and `cores/` are new** — fewer edits, but the root keeps ~20 entries
  and the "what is this module allowed to know" question stays answerable only by name.

### The questions for the analysis pass

1. Is a `periph/` layer worth the churn, or does Rust's flat `foo.rs` + `foo/` convention already carry enough meaning
   when the *names* stop lying (i.e. once the parts and the board are gone)?
2. `cores/` at 3458 lines with no README: split by responsibility, or does it stay one module because the claim tables and
   the planner share state?
3. Should `alias`, `route` and `record` be public at all, or are they implementation detail that only looks like API
   because they are modules?
4. Where do the parts' *primitives* belong once the parts leave — `bus` (a shared-bus wrapper) is infrastructure every
   part needs, and `microphone` currently uses LDMA directly. Is `infra/` the right home, or does the HAL need a
   documented "drivers of parts sit on top of these five things" contract?

---

### Measured 2026-11-28: which crate owns each part, and why the first move failed

An attempt was made to empty the HAL of `display`, `sensors` and `pcf8563` in one move. It was reverted with the tree
green, and the measurement it produced is worth more than the move would have been:

- **`board.rs` touches `buzzer` (9 references) and `microphone` (8), and none of `display`, `sensors`, `pcf8563`.**
- **47 of the HAL's 53 examples call `Board::take`.** `board` is not a leaf to be lifted out; it is the node that drags
  the examples, so it moves last, not first.
- **The parts' owner is decided by the hardware, not by taste.** The **module** (XIAO MG24 Sense) carries the
  LSM6DS3TRC IMU and the MSM381 microphone; the **expansion base** carries the SSD1306 OLED, the BME680, the PCF8563
  and the buzzer. Putting `sensors/` wholesale into the base — which is what the reverted attempt did — gives the base a
  device that physically sits on the module, and the base would then have to depend on the module it is supposed to
  sit under. The compiler refused it in four places, which is how the seam was found.
- The only HAL dependency of those three modules is `crate::bus::{BusError, I2cBus}` — public. They move cleanly; it is
  the *side of the seam* that has to be right first.

**The order that follows from the measurement** (mechanical, no judgement left in it):

1. Split `sensors/` by owner: `lsm6ds3trc` → module BSP, `bme68x` → base BSP.
2. Move `display/`, `pcf8563.rs`, `buzzer.rs` and the base's `bme68x` into `xiao-expansion-base-bsp`; the base's IMU
   examples take a dependency on `xiao-mg24-bsp` (base → module, the direction the hardware already has).
3. Then — and only then — `board.rs` can shed its `buzzer` and `microphone` convenience APIs and move to the module BSP
   with the 47 examples that call it.
4. The HAL keeps what the chip owns. `microphone` stays until step 3, because `board.rs` holds it.

### Done 2026-11-28 (`56f46f7`): the module's two parts left the chip crate

Operator's rule, verbatim: *«o imu e o microfone ficam no bsp da placa»*. `lsm6ds3trc` and `microphone` now live in
`xiao-mg24-bsp`; `bme68x` went to `xiao-expansion-base-bsp`, where the base's own bus reaches it. The HAL is at 34 public
modules and `board.converter()` became `board.iadc0_for_microphone()` -- the chip's concerns (claim, odd bus, IADC clock,
HFRCOEM23) with no driver type crossing a crate boundary. `alias` had to become public to follow its only remaining
consumer out of `pub(crate)`; `wdog` and `i2c` keep using it in place.

Remaining, and the order does not change:

1. `display/`, `pcf8563.rs` and `buzzer.rs` to the expansion base (the base already uses all three; nothing in the HAL's
   `board.rs` touches them).
2. `board.rs` loses its `buzzer` and `pace_microphone` conveniences, then moves to `xiao-mg24-bsp` with the 47 examples
   that call `Board::take`. This is the last step, because it is the node, not a leaf.
3. What is left in the HAL is what the chip owns.

Two of this pass's tools were wrong and are recorded so they are not repeated: `git checkout -- .` does not undo a
**staged rename**, and `git clean -fdq` is the prohibited command — it destroyed the in-flight destination copies. Nothing
was lost (the originals were in `HEAD`), the copies were parked in `_trash/`, and the tree was verified clean before
anything else was touched.

## How this list is used

The operator decides when an analysis pass runs and with which model. When it does, hand over **this file** and
`docs/04-reference/PRODUCTION-READINESS-REVIEW-2026-11-28.md` (the previous outside review, verbatim, 34 findings) --
the first says what is still open, the second what an outside reader found before. Entries here that the analysis
closes move to the queue with their commit; entries it adds come back into this file.

Nothing on this list is dispatched, published or sent anywhere by an agent. The list is a document.
