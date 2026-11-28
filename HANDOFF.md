# HANDOFF — EFR32MG2X-RS (XIAO MG24 Sense + Expansion Base)

**State: green.** Branch `master`, pushed to `origin` (`bitscrafts/EFR32MG2X-RS`). The Expansion Base
was found faulty on 2026-11-15 and is away for replacement (about a month); that does not remove
anything already measured with it — those dates stand — and the examples that need the carrier say so
until another one is on the bench. The board left running `hal_wdog_feed`, its record `PASS`.

## Session 2026-11-28 (late) — a queue, and ten rows of it closed

**State:** `master` clean, gate **PASS**, 105 host tests, HEAD `356830e`. The board is attached and idle. **Nothing was
published**, and nothing in this session touched crates.io.

The operator's words that started it: «para haver 'production ready' tem de haver uma qualidade minima, um minimo de
usabilidade no hal. algo que alguem sem muita duvida possa usar no seu produto». An outside review (Opus, 90 turns, 34
findings: 6 blocker / 21 major / 4 minor / 2 note, 104 `file:line` citations) is filed verbatim at
`docs/04-reference/PRODUCTION-READINESS-REVIEW-2026-11-28.md` with its provenance. The work it produced is a queue at
`docs/03-development/PRODUCTION-READY-QUEUE.md`: one row per defect, each with the measurement that closes it.

**Closed in this session, each with its own commit and its own measurement**

| row | what it was | evidence |
|---|---|---|
| R1 R2 | `Delay::new` never started the tick; the reload ignored a clock change | `delayclk: d1=199995 e1=0`, control `x=400016` |
| R3 | the front page neither compiled nor linked | `check-readme-snippet.sh` in the gate, with `--self-test` |
| R4 | `pin.rs` said `DOUT` has no set/clear window; the silicon says otherwise | `pac_gpio_alias`: `p=1 s=1 c=1 n=1` |
| R5 | a wait that crosses the SysTick reload lost 491 of 500 us; `free()` + reprogramming hung | `loss=0 early=0 g=19981`, control `loss=491 early=4` |
| R6 | arming a compare disarmed the overflow, and the wide tick went backwards 36.4 h | `sysrtcovf: after=1 lost=0 wraps=1`, control `after=0 lost=1` |
| R7 | a write that could not be synchronised was attempted anyway | `sysrtcsync: refused=1 nowrite=1 accepted=1 wrote=1` |
| R8 | async I2C never recorded a waker; only busy-poll executors worked | `i2c-async: ... wakes=12`, control: no record |
| R9 | a forgotten DMA guard let the controller write freed memory | `check-dma-soundness.sh` in the gate; stack buffer refused for the right reason |
| R10 | `Board` kept the DMA controller to itself | `dmairq: ok=1 n=2047 am=2047` through `board.dma()` |
| R19 | `Board` swallowed the core peripherals and gave none back | `Board::core_peripherals()`; both wrong orders measured first |

**What the queue still holds**, in the order it should be attacked: R11 (`Board::adc` hands out an IADC whose clock may
not be running), R12 (`Adc::read_on` returns `SINGLEDATA` without popping), R13 (`EdgeWatch::bind` keeps a
`debug_assert` that release builds do not, and GPIO mode writes are read-modify-write), R14 (pins are not owned: two
handles can drive one pin), R15 (nine bounded waits that do the write after failing), R16 (ACMP cannot wake the part;
two EM2 doors), R17 (two drivers for one SYSRTC), R18 (unmangled globals with generic names), R20 (the HAL is a board
crate), R21 (false SAFETY notes), R22 (README tables and the LDMA/microphone claim), R23 (`mg24` feature, second
`device.x`), R24 (14 of 17 error types cannot be printed).

**Two instruments earned their keep by being wrong first**, and both are now in the gate: the delay instrument's
control read green until the request was sized from the counter's own phase, and the DMA soundness check passed once
because `board.dma()` did not exist -- a different defect wearing the same verdict, which is why it now greps the
compiler's *reason*.

## Session 2026-11-28 (night) — the parity audit closed, and a gate that went red on a green tree

**State:** `master` clean, gate **PASS**, 105 host tests, tree building, board attached and idle. HEAD `2bf70e7`.

**Done tonight**

1. `docs/04-reference/SDK-PARITY-AUDIT-2026-11-28.md` — **all twenty rows carry a verdict**. One defect (the PCNT's
   `CMD`), one statement corrected (the `clock/` module's claim about the crystal), two measured parities (`pcnt`,
   `letimer`), the rest read and found at parity or outside what this crate drives. The rules at the top of the file
   are what keeps the remaining work honest: plain `EN` is accepted almost everywhere, and a module that works is
   evidence about that block, not about the family.
2. `letimer.rs` — flag clearing moved to `pac::aliases::clr`, with the base from `Letimer0Ns::ptr()` (the PAC's address,
   not the handle's -- the difference that cost the PCNT a fault). Recorded: `seq=1 PASS len=173`.
3. `clock/clocks.rs` — a **false** statement corrected: the crystal *can* be started (`CMU_CLKEN0.LFXO`, bit 23,
   `efr32mg24_cmu.h:545`). What is absent is the readiness bit (`STATUS.LFXORDY` does not exist on this part; only
   `CALRDY`). Selecting LFXO stays refused, for a narrower and truer reason.
4. `/projects/docs/01-overview/DO-NOT-REPEAT.md` §11 — a gate run beside another `cargo` job in the same target
   directory reports a shortfall that does not exist (7 examples read as 5, 27 as 8). Re-run alone: `VERDICT: PASS`.
5. **The timer had two period planners and the tested one was not the shipped one.** `timer/mod.rs` took the first
   prescaler that fitted and clamped `TOP`; `libraries/timer-core::period_for` compared every candidate, reported ppm
   and refused the impossible -- and only the second was under test. The planner now lives in
   `crates/efr32mg2x-hal/src/cores/timer.rs`, the library is a shim, and the handle answers
   `get_actual_frequency()` / `get_frequency_error_ppm()` instead of only echoing the request. Measured twice,
   byte-identical: `want=1000 actual=1000 ppm=0 top=18999 measured=960` (`measured` is the polled witness reading 4%
   low because the loop costs about the period; both attempts to remove that bias are recorded in the example,
   including the counter read that returned `counts=235` because the counter wraps once per period).
6. Five examples and the async I2C source are translated, and the three instruments among them were booted again
   afterwards (`hal_i2c_async` `pending=23 irq=12 wfi=12`, `hal_sysrtc_wide` `spin_wall=997` against `spin_ms=1000`,
   `hal_sysrtc_wrap` `delta=4096` across the wrap) -- a translation that changes a number is a defect.
7. `scripts/check-core-split.py` now **runs in the gate**. It had existed since July, called by nothing, and the timer
   duplication is what that cost. Three of its five failures turned out to be its own line-counting (a `pub mod`, a
   wrapped `pub use`, a `#[cfg(test)]` harness), each now a case in its self-test; `gpcrc-core` declares itself a
   reference implementation in `libraries/gpcrc-core/REFERENCE_IMPLEMENTATION` and is reported by name rather than
   passed over.

**Open**

- Portuguese in the code: **182 comment lines across 13 files** by the word-based count, not the 0 the accent count
  first reported (that check certified a false green -- `clocks.rs:138-144` still holds an accent-free copy of the
  HFXO reasoning). Worst offenders: `rail_ieee802154_tx.rs` (60), `apps/dosimeter-ble/src/main.rs` (42),
  `embassy_driver_systrc.rs` (20), `hal_em2_sleep.rs` (13), `embassy_task_systrc.rs` (12), plus 3 in `i2c/mod.rs`.
  Both counts and what each misses are in `docs/05-operations/LANGUAGE-DEBT-2026-11-28.md`; the lesson is
  `DO-NOT-REPEAT` §12.
- LFXO for real: start the gate, settle for a time from the crystal's specification, then **prove the rate** against
  an independent base (SYSRTC on the LFRCO). A measurement, not a register.
- The parity audit's rows are all read, but "read" is not "exhausted": `usart`/`eusart`, `spi` and `i2c` were compared
  on the order of their writes and their aliases, not register by register against every branch of the vendor's
  driver. The next pass, if it happens, starts with `em_usart.c`'s timeout and auto-baud paths, which this crate does
  not implement at all.
- `apps/dosimeter-ble`: 6 warnings; the gate does not run `deny(warnings)` under `apps/`.
- One history wart from tonight: the language translation landed under the handoff commit's message because two
  commits were launched on the same index. The tree is correct and pushed; only the message is wrong, and rewriting
  it would cost more than it buys. The rule is now written in `DO-NOT-REPEAT` §11.

**The lesson of the night, beyond §11:** a hypothesis dies against the vendor's own code, not on the bench. The PCNT's
`CMD` cost four experiments; `em_pcnt.c` says it on its first page.

## Session 2026-11-27 — TIMER1–TIMER4 measured, and the constructor nobody could call was wrong twice

**State: green.** Branch `master`, pushed. Board left running `hal_timer_instances`, `status=PASS`
(`timers: ms=50 o1=48 o2=48 o3=48 o4=0 stopped=0 top=18999 want=1000 clean=1 refused=1`, three boots identical).

The four rows in the coverage boundary that read "compiled, not measured" for `TIMER1`–`TIMER4` were not laziness: the
driver's only constructor took a `&FrozenClocks`, and `FrozenClocks` owns the CMU that the `Board` owns, so **no
`Board` hand-out could build one**. Making them reachable took:

- `TimerN::new_at(timer, config, hfclk_hz)` — the shape `usart` and `i2c` had already adopted; `new` now delegates.
- `Board::timer1()` … `timer4()`, one claim each (`Slot::Timer1`…`Slot::Timer4`, `SLOT_COUNT` 17 → 21).
- `Board::open_timer_branch()` — `CLKEN0.HFRCOEM23`, `FORCEEN`, wait `STATUS.RDY`, `EM01GRPACLK = HFRCOEM23`. Gating
  `CLKEN0.TIMEn` alone is not enough: the first register write faults.

**Two defects came out of the first run, both in code that had never executed.** The constructor enabled the block
*before* writing `CFG`, which faults (`Escalated BusFault ... at 0x4004c004` = `TIMER1`'s `CFG`); with the order fixed,
`TOP` turned out to fault the other way round, with the block disabled (`... at 0x4004c01c`). And `clear_overflow()`
cleared **`TIMER0`'s** flag from every instance, because the base was hard-coded in the macro that generates all five
drivers. A crate with one measured timer cannot see either.

The measurement counts **overflows**, not the raw counter: `CNT` advances at the oscillator and wraps at `TOP`, so
counting `CNT` measures the clock while counting overflows measures the period the driver was asked for. 48 overflows
against a 50 ms SYSRTC window at 1000 Hz is a measured ~960 Hz; the two oscillators are not the same to 1 %, and the
tolerance (±3 in 50) still refuses a stopped counter or a prescaler off by two.

**Uncommitted by design:** nothing. `scripts/check-missing-docs.py` and the 41-file `missing_docs` sweep were committed by
the night cron at 15:31 (`e878719`) after this session's edit to the coverage boundary was already in the tree; that
edit went in separately as `437c752`, and this session's work follows it.

**Next:** `EUSART1` is the last "compiled, not measured" row; then the PRS consumers beyond the IADC trigger; then the
modes in section 3 of the boundary (SPI/I2C slave, 9-bit, IrDA/ISO7816, I2S, IADC scan, timer input capture).

## Session 2026-11-25 — SPI and USART measured, the CI that built a quarter of the tree, and a safety sweep that found the buzzer dead

**State: green.** Branch `master`, pushed. Board left running `hal_usart_link` (jumper D6–D7 fitted, record `PASS`).

This session closed the four items that stood between the tree and a publishable 0.1.0, and each one turned out to be
more than a documentation fix.

- **SPI**: `hal_spi_loopback` drives the board's own pads (D10 = PA5 MOSI, D9 = PA4 MISO, D8 = PA3 SCLK) with a jumper
  between MOSI and MISO, and carries a **measured control**: moving MISO to a pin no jumper reaches gives
  `in=ff..ff` and one accidental match out of eight. Routing for USART0 and EUSART0 had to be written first — the HAL
  had `route_i2c0` and nothing else, which is why `spi` and `usart` were drivers that reached no pad.
- **USART**: `hal_usart_link`, jumper D6–D7, `PASS out=6 in=6 ok=6 45 46 52 33 32 21`. Two defects fell out of
  writing it: a six-byte burst overruns the two-deep receiver (`in=3 ok=2 45 46 21`), and a floating RX line reports
  `0x00` often enough that a byte-counting echo test passes on a board with nothing attached.
- **The `dwt` trap**: `dwt::start()` now proves the counter moves and returns `DwtError::NotRunning`, so a frozen
  counter cannot be read as zero.
- **CI**: `check-examples-build.sh` carried a hand-written list of 26 examples while the workspace had 107. The HAL
  alone shipped 22 and the script compiled 4 — every instrument added since mid-November was outside CI, and the green
  verdict was about a quarter of the tree. It now builds every example of every crate and refuses a tree where an
  example cannot be reached. **107 examples, 9 crates.**
- **Safety sweep**: 197 `unsafe` sites annotated, `scripts/check-safety-notes.py` added to the gate. Writing the notes
  found three stacked defects on the buzzer path (`CC0_CFG` written with the counter enabled → bus fault at
  `TIMER0 + 0x60`; `EN` crossing the clock domain; the calibration reading `CYCCNT` that was never enabled). Result:
  `PASS buzzer tick=19000000Hz top=3518 tone=2700Hz`.

Then F10, the last item that kept the API below B: `Board` handed out unlimited aliases of its singletons, because every
hand-out built a driver from a `steal()`. It now goes through a claim table (`cores::slots`, host-tested in
`libraries/slots-core`), a second request is refused by name, and `hal_one_of_each` measures it on the board:
`PASS one-of-each: sysrtc=1 sysrtc2=1 adc=1 adc2=1 wdog=1`. `mod cores` also stopped being public API; what a consumer
needs from it is re-exported by `sysrtc`.

Documentation grades moved: evidence B− → **B**, safety C → **B**, publication hygiene D → **B**, API C+ → **B**. What is still below B
is API hygiene (C+: `Board` hands out unlimited aliases, `pub mod cores` is public) and error handling (`wdog` returns
`Error::Locked` for a timeout).

## Session 2026-11-24 — the six red examples, all closed, and three of them were the instrument lying

Every example the HAL README listed as "ran, and the record says it did not work" now has a dated PASS. Half of them
were not driver defects at all: the record itself was broken.

1. **`hal_timer_compare`** — nothing was wrong. `late=1 fired=1`, one tick after the deadline, with the stale flag
   drained first. It had simply never been re-measured after that fix.
2. **`hal_imu_read`** — a `copy_from_slice` of 7 bytes into `buf[..8]` panicked before the record was written, so the
   example was filed as "writes nothing the harness can read". A silent panic in an instrument reads as missing data.
   `PASS imu 6a x-351 226 940 |a|=1028`.
3. **`hal_timer_ticks`** — two failed instruments before a working one. See below: it is the DWT finding.
4. **`hal_emu_voltage`** — the example rewrote its own verdict as `info` every second, so a reader over SWD never saw a
   verdict; the two historical readings (`ok , ok` and `ERR , ERR`) cannot be compared because neither had a status.
   Five round trips per boot now, three boots: `5/5 , 5/5` every time.
5. **`hal_mic_level`** — already fixed on 2026-11-21 (the LED PWM was fighting the microphone for TIMER0) and the
   README kept the old failure. `PASS mic 8 rms=7 pk=18 n=128`.
6. **`hal_wdog_feed`** — a real driver defect, and the note on file blamed the wrong register.

### The DWT cycle counter only runs while a debug session is attached

Two probes, both anchored outside the firmware: **detached**, two readings 10.8 s apart on the host clock gave the same
`c=29605` while the SYSRTC advanced 346 091 ticks (32 060 Hz, correct); **attached** under `probe-rs run`, DWT/SYSRTC
came out at 578.4 against the 579.8 that 19 MHz / 32.768 kHz predicts. So the counter is right while attached and
frozen while detached -- it lives in the debug power domain, and `DEMCR`/`CYCCNTENA` read back set while it stands
still. The tick example now uses **TIMER0** (HFRCOEM23, nominal 19 MHz) as the fast-clock reference and reads `cyc=1896280 fast=18961kHz`.
Record: `docs/04-reference/DWT-NEEDS-A-DEBUG-SESSION.md`. **Any `dwt` number in this repository is only valid if the
probe was attached when it was taken**; `hal_mvp_bench`, `hal_sysrtc_wide`, `module_clock_probe`, `module_mic_rate`
and the dosimeter's cycle budget are all in that class.

### The watchdog: `feed()` wrote `CMD` without waiting for the previous clear

`probe-rs run` named the frame: `BusFault (Precise data access error) at 0x5b00400c`, `Wdog::feed`, the `CMD` write --
not `CFG`, which the older note blamed (`0x0c` is `CMD`). Ruled out one boot each: the window alias (same fault at both),
the configuration lock (same with `lock_config()` removed), the LF clock source (same with `HCLKDIV1024`), the pending
PRS flags (same after clearing them). While faulted the block reads `IPVERSION=1 EN=1 CFG=0x000a0020 SYNCBUSY=0` and
`CMU_CLKEN0` bit 13 is set: alive, configured, and only `CMD` refusing.

**`SYNCBUSY` has one bit on this part -- `CMD` -- so the driver's `wait_syncbusy()` after the `EN` write waited for
nothing.** Two feeds back to back were therefore the failing case: the second `CMD` landed while the first was still
crossing into the WDOG's clock domain (LFRCO, 30.6 us a cycle). `feed()` now waits for `SYNCBUSY.CMD` before and after
the write, bounded; the control (both waits removed) puts the fault back, and the fix reads `fed 95 st80000000 sb0
lock1`. Also measured: with `CMU_CLKEN0.WDOG0` clear -- its reset state -- **any** access to the block faults, reads
included (`IPVERSION` at `0x5b004000`), which is why the example reads its registers only after `board.wdog()`.

## Session 2026-11-23 — the I2C bus survives a refusal, the DMA stop is proven, and yesterday's diagnosis was wrong

**Closed: the I2C bus survives a NACK.** The record, read back off the part:

```
i2c-rec: «antes=0x6a erro=1 depois=0x6a wr=1 rd6=1 nz=1 volta=0x40»     status=PASS
```

The cause was **not** a held bus. `IF` is RW on this part and its flags are sticky, cleared only through the
`IF_CLR` alias at `+0x2000` (RM 22.3.8.2; `I2C_IntClear` in `em_i2c.h`); the `HwBus` written the day before wrote 1 to
the **plain** register, so the NACK of transaction 2 was still asserted when transaction 3 began, and `write` — which
checks the flag before loading a byte, to tell a refusal from a timeout — refused transaction 3 on the strength of
transaction 2. The previous session's conclusion, "`BUSHOLD` is a level, the bus is genuinely held", was wrong:
`STATE.BUSHOLD` means "the bus is currently held by **this** I2C module", the module pausing for software.

Attributed with a control, not with a pass: with only the clear put back on the plain `IF` (everything else kept) the
record returns to «depois=0x00», FAIL; restored, PASS. `abort()` is now `ABORT|STOP` in one command, wait for `BUSY`,
`CLEARPC`, `CLEARTX`, then all sticky flags through `IF_CLR`, in the order RM 22.5.4 gives. `I2c0::write` and
`read` were rerouted through `cores::i2c` so every blocking entry point aborts on error; `I2c1`'s `write_read` became
one transaction with a repeated START; 372 lines left `src/i2c/mod.rs` and 146 arrived in their place.

**The instrument was extended, because the reuse needed its own proof**: `wr=1` is a plain `write` read back
(`CTRL1_XL` = 0x40, then restored), and `rd6=1 nz=1` is a **six-byte** burst of accelerometer data that is not zero —
which is also what closes `I2C0-READ-DEFECT.md`, whose fourteen measurements all shared the same blind spot (the
"clear all 22 IF bits" attempt wrote to the plain register and cleared nothing).

**Docs corrected where they asserted the old defect**: `I2C0-READ-DEFECT.md` (status closed, rows 8/9 annotated),
`I2C-RECOVERY-STATE.md` (rewritten), the HAL and PAC crate docs and the HAL README template — the generator checks the
README against the tree but cannot see a hand-written number, and "twenty-one modules, ten examples" was stale on both
counts (26 `pub mod`, 20 examples).

**Still open, named rather than implied**: a *follower* that genuinely holds SDA low needs nine clocks on SCL and a
STOP, with the pins taken from the peripheral; nothing in this repository produces that condition, and the criterion
that would recognise it is written in `I2C-RECOVERY-STATE.md`. The blocking `embedded-hal` `transaction` still emits
one STOP per operation (the async path does not).

### The same session, second item: `dma::Channel::stop()` is proven, and the instrument had been reading the wrong bit

**Closed: `stop()` disables the channel.** Record from the part:

```
dma-stop: st0=0 armed=1 stA=1 busyA=0 stS=0 ctl=1 stRe=0 stS2=0      status=PASS
```

The old instrument read `CHBUSY`, got `busy_armed=0` and could not answer — not a race but the wrong register:
`CHBUSY` (RM 25.7.13) means "this channel is transferring", and an armed channel can sit waiting. `CHSTATUS`
(RM 25.7.12, 0x02C) is the per-channel **enabled** state, and it is readable at any time. With it: enabled while the
guard holds the buffer (`stA=1`), disabled after dropping the guard (`stS=0`), and a second `stop()` idempotent
(`stS2=0`). Control in the other direction — `stop()` put back to `chen().bits(0)`, which the manual says has no
effect — flips exactly those three: `stS=1 stRe=1 stS2=1`, FAIL.

**A second defect the measurement found**: the blocking `transfer()` returned with the channel **still enabled**
(`stRe=1` before the fix) — transfer complete, borrow over, descriptor still owned by the hardware and reachable by a
later request. `transfer()` now calls `stop()` before `Ok`, and the record shows `stRe=0`. Full record, including why
`CHBUSY` could not answer: `docs/04-reference/DMA-CHANNEL-STOP.md`.

## Session 2026-11-22 — the async I2C works, three guards were lying, and two fixes are not proven

Intervention paused here. Everything below is committed and pushed; `master` is at `edd5acd`, gate green, tree clean.

### Closed, each with the measurement that closed it

1. **The async I2C reads the IMU alone.** `i2c-async: who=0x6a pending=145 irq=0 wfi=0`, no blocking call before it.
   The bug was a missing **NACK on the last byte**: every byte was read with ACK, so the slave was never told to
   stop driving data, the master never closed the reception, and what the markers showed was a held bus with no
   error. The correct sequence was already in the crate -- `cores::i2c::write_read` calls `read(i != last)` -- and
   the first version of the async file was written from memory instead of from it. Six flashes.
2. **The gate's own guard was dead.** `cargo tree -p "$name" --edges normal,build -e no-dev`: the directory name
   instead of the package name, two flags cargo refuses together (exit 101), stderr to `/dev/null`, and the `else`
   branch printing "no hardware dependency" for all 18 libraries, always. Fixed, with controls in both directions
   against real `cargo tree` output. It never ran before today.
3. **`dma::Channel::stop()` disabled nothing.** It wrote zeros to `CHEN`, a write-1-to-set register; the disable
   register is `CHDIS`. A `Transfer` could end the borrow of a buffer the DMA was still writing into, from safe
   code. The timeout path had the same defect. Both fixed; `is_busy`/`channel_busy`/`trigger` added so a caller can
   tell a working `stop()` from the one that did nothing.
4. **DMA could never be armed at all.** `CMU_CLKEN0` gates LDMA and LDMAXBAR on **separate** bits and only LDMA was
   set, so the first write of the peripheral-to-memory path (`LDMAXBAR->CH0_REQSEL`) was a bus fault. Found by
   elimination with one marker per register write. With the clock on, the arm returns: `armed=1`.
5. **SYSRTC channel 0 ownership decided** (`SYSRTC-OWNERSHIP.md`): it stays with the Bluetooth sleep timer; the
   application takes 1 or 2. Enforcement (a token the compiler checks) is named and not written.
6. **The IMU FIFO measured and rejected** (`IMU-FIFO-MEASURED.md`): the driver already bursts 12 bytes per sample,
   so the FIFO saves 1.8 points of bus occupancy for a 384-byte buffer and a new API. It would buy contiguity, which
   is a product question, and that is written as the condition that would change the answer.
7. **The GPIO wake item was withdrawn**: INT1/INT2 of the LSM6DS3TR-C are no-connects on this board (schematic sheet
   06), so there is nothing to interrupt. The review's item 5 is half impossible here, and the postscript in
   `HAL-OPUS-ANALYSIS-2026-11-22.md` says so.

### Open, with the exact next step

**The I2C bus does not survive a NACK.** Measured, in this order:

```
«antes=0x6a  erro=1 (Nack)  depois=0x00»         hal_i2c_recovery, the instrument
IF = 0x109f9 before the last START:  bit 7 NACK set, bit 11 BUSHOLD set
START_INICIOS = 4, START_EXPIRADOS = 0         so the START is not the culprit
```

Transaction 3 is refused by a **ghost**: the NACK flag from transaction 2 is still asserted, and `write` reads it
inside its `txbl` wait, so the first byte returns `Nack` without touching the bus. `abort()` clears `NACK` and
`BUSHOLD` and both are set again at the next read -- clearing the flag does not clear the condition, because
`BUSHOLD` is a level: the bus is genuinely held.

Next step, and it is a **design decision before it is code**: nine clocks on SCL, then a STOP, then hand the pins
back to the I2C peripheral. That needs the pins taken away from the peripheral and returned, which is who owns the
pins during recovery. The cheap alternative -- re-initialising the peripheral after an abort -- hides the condition
instead of clearing it and should be recorded as such if it is ever taken.

`dma::Channel::stop()`'s effect is still unproven on hardware: a software trigger drains 64 bytes between two
statements, so `CHBUSY` reads idle again before it can be sampled. The instrument that would prove it is an
IADC-driven transfer or a DMA interrupt reading `CHBUSY` from inside the handler.

### Environment facts for the next session

- The container root filesystem is **full** (a few hundred MB). `TMPDIR` must point at the big volume:
  `export TMPDIR=/projects/_tmp/tmp`, or `cargo` fails with no explanation. `/projects` has ~77 GB free.
- `/tmp` holds ~70 GB across ~181 000 entries, much of it `/tmp/orki-test-*` from another session's test runs. It
  is not this project's, and it has not been touched.
- The board is on `10.10.10.217` running `hal_i2c_recovery`, not the product. **The operator asked that the product
  not be restored until he says so.**

### Process lessons this session paid for

- A count of steps is not an attribution of the failing one: "13 passos, last = abort" was read as "fails on the
  repeated START", and the next instrument disproved it. Two commits were spent writing the wrong answer down and
  then correcting it -- cheaper than building a fix on the wrong register, which is what almost happened.
- `.gitignore` swallowed two real files in one day (`*recovery*.rs` an example, `*RECOVERY*.md` a document), both
  times with a hint nobody read and a commit that exited 0. Both rules now exclude `docs/` and `examples/`.
- A `str.replace` that does not match applies nothing and says nothing: one measurement was concluded from a
  firmware that never contained the code under test.

---

## Session 2026-11-17 (evening) — BLE measured encrypted end to end, and five HAL defects closed

1. **The link is encrypted, and it is the device that says so.** Pairing once, then after a reset of the MCU with no
   pairing, the host reports `Connection successful / Bonded: yes / Connected: yes` and the device reports `sec=1`,
   `mtu=247`, `windows=3780`, `published=60`, `dfail=0`, `disc=0`, `adv=0`. The load-bearing number is `sec=`, not the
   host's `Bonded:` line: the host prints that from its own bond store whether or not the link is encrypted, and this
   project made exactly that wrong claim once. What was missing was one vendor instruction —
   `sl_bt_sm_increase_security` on connect — and nothing ever issued it.
2. **The product refuses to be built without the external bonding database.** `module_ble_dosimeter` declares
   `required-features = ["stack", "sense", "external-bonding"]`, so a plain build stops with a clear message instead of
   producing a device that pairs, stores a bond and cannot find the key after a reset.
3. **Five review findings closed, each measured or bounded.** H1 (DMA linked to `LDMA->IF` at 0x50 instead of
   `CH0_CTRL` at 0x64, confirmed against the PAC), H3 (eight sites "cleared" flags by writing 1 to `IF`; this family
   clears through the `_CLR` window at +0x2000), H14 (the microphone's level was measured about a fixed 2048 while the
   converter's bias is 2391 — it published 343 for a signal of 8), H16 (FIFO overflows are now counted: `ovf=0` over
   3780 windows, so latent, and visible from now on), H20 (fourteen I2C waits bounded, `Error::Timeout`).
4. **Two defects the day's own checks caught, both mine.** The first H14 fix computed the variance in closed form and
   reported `rms=51` for a window whose extremes allowed at most 25.5 (Bhatia-Davis): the invariant written to keep the
   numbers honest rejected my arithmetic. And the report's source checker treated a row with no openable source as a
   *skip*: it is now a failure, and it immediately found a row citing "this repository".
5. **What blocks the rest of the HAL queue.** The I2C transaction model (repeated START) and the ADC's analogue bus both
   need things this project does not have: pin routing for the hardware I2C (`I2c0::new` configures no pins; the board
   exposes only the bit-banged bus) and the reference manual's pin-to-analogue-bus table for `GPIO->ABUSALLOC`. Both are
   named in the code where the gap is, rather than guessed: a plausible number from the wrong pin is the failure mode
   this queue exists to prevent.
6. **Where the work continues.** `_tmp/ble-plan/PLAN.md` (12 steps, `file:line`), `_tmp/ble-plan/IMPLEMENTED.md` (what
   the implementation pass completed and what it could not verify), `docs/04-reference/BLE-OPERATIONAL.md` (what is
   measured and what is open), and the open-items table in §7.6 of the dosimeter report.


## Session 2026-11-15 — the board learns to talk back, and the carrier steps out for a while

1. **The Expansion Base is faulty and away for replacement.** Seated in it the module's debug port is
   silent from both probes and both read paths, the application never starts, and a component on the
   base heats with USB power alone — reproduced on a second host, so host, cable, programmer and
   firmware are all excluded. With the base removed the module flashes, verifies by read-back and
   runs. Full evidence and the rail-by-rail procedure: `docs/01-getting-started/EXPANSION-BASE-SWD-FAULT-2026-11-15.md`.
2. **The board can be watched while it runs.** `defmt` + `defmt-rtt` + `panic-probe` are wired for
   both crates (`-Tdefmt.x` from each crate's own `build.rs`, `DEFMT_LOG=info`), and the shared mailbox
   module now sends the same record over RTT — so every example streams live and a fault arrives with
   a backtrace instead of silence.
3. **Three causes behind the SYSRTC fault, each with an exact address.** Writing the group registers
   with the SYSRTC's clock gate still off (`0x500a8068`), then STOP+EN_CLR followed by a CFG write
   (`0x500a800c`, even with SYNCBUSY polled); the second clock selection is now made with the counter
   running. Measured: LFRCO 32800 ticks over 19000025 cycles, ULFRCO 992 over 19000020.
4. **Three examples were reporting another program's result, and are fixed.** `pac_minimal`,
   `pac_sysrtc_rate` and `pac_sysrtc_trace` never touched the diagnostic slot, so their rows carried
   whatever the previous binary had written. Every example now invalidates the slot in the first
   instruction of `main`, and `hal_timer_compare` drains its stale compare flag before claiming a pass.
5. **One name per crate, and the board hands out its own peripherals.** The PAC and HAL libraries now
   derive from their package names (`efr32mg2x_pac`, `efr32mg2x_hal`), and the gate's layering rule —
   no PAC type named outside the PAC crate — is satisfied by `Board::emu()` and `Board::wdog()`.
6. **Published: not yet.** `crates.io` refuses the name until the deleted-crate cooldown ends
   (2026-11-16T03:57:22Z); a job is queued for 04:05Z. The HAL stays unpublished by decision.

## Session 2026-11-14 — Bluetooth closes, and what closed it

1. **The Bluetooth stack works on hardware.** Beacon advertising with a name, scanning that decodes a known address, a
   connectable GATT server with read, write and notify, and the firmware echoing written bytes in its notifications --
   so the proof cannot be answered by a host cache.
2. **The BME680 reaches a phone.** `base_ble_env_gatt` publishes the carrier's sensor as the standard `0x181A`
   Environmental Sensing service with `0x2A6E` temperature, `0x2A6F` humidity and `0x2A6D` pressure, read and notified.
   Verified on the user's phone with nRF Connect, and byte for byte by `scripts/host-env-verify.py`.
3. **The heap defect that broke a second connection is contained.** A vendor-blob write of about 136 bytes into a
   64-byte allocation destroyed the block header that followed it, dropping 57 KiB of a 64 KiB arena out of reach.
   Blocks now carry 256 bytes of slack: with a client connected the arena keeps 53720 bytes instead of 72.
4. **The PSA layer for pairing exists and is verified on the board** -- P-256 generation, public-key export, ECDH,
   AES-CMAC, AES-CTR, AES-ECB -- behind a catalogue switch that is off in the product build.
5. **Documentation and hygiene for publication.** No references to the internal bench host or account remain; the
   vendored OpenOCD binary and three third-party `.hex` files left the tree (13 MB); the internal book tooling left the
   repository; CI now runs the same gate as the bench instead of a step that could not fail, and
   `scripts/check-examples-build.sh` builds all 26 examples with the features they declare.

**The one open question:** with the security manager enabled a pairing request is accepted and then fails at a DHKey
check with `pg=0 pe=0 pa=0` -- no cryptographic call was made -- so the fault is before the key exchange. The component
stays out of the product build until that is answered.

## What runs today, and the evidence

| example | layer | evidence |
|---|---|---|
| `pac_env_display` / `hal_env_display` | PAC / HAL | `T=31.9C P=1015hPa H=68.3%` on the panel |
| `pac_bme680` | PAC | Bosch compensation, `par_t1=25975` |
| `pac_rtc_read` | PAC | real calendar read |
| `pac_oled_hello` / `hal_oled_hello` | PAC / HAL | text on the 128×64 panel |
| `pac_gpio_button` / `hal_button` | PAC / HAL | `PC01` pull-up, `DIN=1` at rest |
| `pac_buzzer_pwm` | PAC | `tone=2700Hz`, intermittent, measured |
| `pac_mic_vu` / `hal_mic_vu` | PAC / HAL | `rms≈550`, 128 samples, LED follows level |
| `pac_imu` / `hal_imu` | PAC / HAL | `id=6a a=970,79,142` (one g) |
| `pac_pullup_probe` | PAC | found the IMU bus by external pull-ups |
| `pac_imu_probe` | PAC | `sda=p1.2 scl=p1.3 a=6a id=6a` |
| `hal_rtc` | HAL | `rtc 2026-11-10 12:00:57 kept` (ticks across resets) |
| `base_fall_detector` | app | `fall selftest real=clean synth=detected` |
| `bsp_env_clock` | BSP | `bsp dev=111 T=31C P=1017hPa H=67` |

## Layering, as built (2026-11-12)

```
crates/efr32mg2x-pac              registers
crates/efr32mg2x-hal              drivers + pin/bus primitives; no board pins anywhere
crates/xiao-mg24-bsp              the module: LED; feature "sense": IMU + microphone
crates/xiao-expansion-base-bsp    the base: OLED, BME68x, RTC, buzzer, button
libraries/motion-detection        domain policy: [i32;3] + dt_us -> Event, zero dependencies
```

Rules the gate enforces: nothing in `libraries/` may pull the hardware stack; every
`*-bsp` crate must have examples; every example living in a directory must be declared in
its manifest. `docs/03-development/EXAMPLES.md` lists each example with the hardware it
needs, and `docs/02-architecture/CRATE-ORGANISATION-RESEARCH.md` explains why the split is
this one (and how rp-hal, nrf-hal, stm32f4xx-hal and esp-hal each do it differently).

## Layering, as agreed

- **HAL = drivers.** A driver answers "what did the device say". Accelerometer range
  and ODR are driver concerns and are configurable; *deciding that 2.5 g is an
  impact* is not.
- **`motion-detection` = algorithm crate.** Hardware free, host tested, no
  dependencies. The fall detector lives here, not in the HAL: an earlier version put
  it in `hal::sensors::fall` and that was wrong.
- **BSP = this board.** Addresses, pins, buses, power gates, conflicts.
  `crates/xiao-mg24-bsp/src/expansion_base.rs`.
- **Examples are applications.** They compose; the dependency runs application →
  algorithm → driver, never back.

## Facts that cost time, do not relearn them

1. **The IMU is on PB2/PB3 (SDA=PB2, SCL=PB3), not on the base bus**, and the
   Arduino variant has the two lines swapped. `PD5` powers it. See
   `docs/04-reference/IMU-INVESTIGATION.md`.
2. **The microphone is analogue**: PC8 enables it, PC9 is the input, IADC0 samples
   it. `IADC.SINGLE` can only be written while the converter is **enabled**; writing
   it disabled faults and wedges the engine until a power cycle
   (`docs/04-reference/IADC-MIC-NOTES.md`).
3. **The on-chip I2C0 master reads and writes** (since 2026-11-23; the fourteen "read defect" measurements were two
   driver defects: NACK on the last byte, and flags cleared through the plain `IF` instead of `IF_CLR`). It reaches one
   pin pair, PB2/PB3 for the IMU; the Expansion Base's PC4/PC5 bus is the bit-banged one
   (`docs/04-reference/I2C0-READ-DEFECT.md`, `docs/04-reference/I2C-RECOVERY-STATE.md`).
4. **`format_fixed` takes value×100.** Passing milligrams raw prints the reading
   divided by 100 — it looks exactly like a dead sensor.
5. **The MVP is compiler-programmed**, not hand-programmable in practice: the
   reference manual removed its register chapter in Rev 1.1 and the SDK compiles
   `.tflite` into register programs. `pac_mvp_add` builds and flashes but does not
   execute yet; next step is a known-good SDK program as an oracle
   (`docs/04-reference/MVP-NOTES.md`).
6. **Flash only through `scripts/flash.sh`** (dry-run by default, refuses
   `load_min < 0x08006000`, verifies by read-back). The bootloader at
   `0x08000000` has been intact after every flash.

## Next, in order

1. Retire the June BSP modules (`board.rs`, `pins.rs`, radio/sensor modules) — they
   compile but were written against an older HAL API and are not what the facade
   uses.
2. microSD (SPI, chip select shares a pin — the facade is where that conflict should
   be refused), then Grove UART/ADC and the servo.
3. A real fall dataset: `hal_imu_monitor` records 15 s at 200 Hz and `pac_imu_capture`
   10 s at 100 Hz; the classifier needs several genuine drops, not shakes.
4. MVP: run a Silicon Labs sample as the oracle, dump the register block before
   `CMD`, diff against `pac_mvp_add`.
5. Radio last, as agreed.

## Fall detector — state at the end of 2026-11-11 (read this before touching it)

**On the board:** `base_fall_detector`, self tests `real=clean synth=ok 200Hz=2/2 400Hz=4/4`.
It classifies **and** records while it classifies, and it beeps three times on a fall.

**Proven with real drops:**

| round | what | result |
|---|---|---|
| 1 | 2 drops, 200 Hz | 2/2 |
| 2 | 5 drops, 200 Hz | 3/3 detectable (two lost their free fall between samples) |
| 3 | 4 drops, 400 Hz | 4/4 |
| 4 | 4 drops onto a bed, real timing | 4/4 — free fall 176–252 ms, landing 11.7–13.8 g, settle 1.04–1.17 s |
| control | handling recording | 0 false alarms **on a time base now known to be wrong** |

**Open, and it is the only thing between "promising" and "validated":** the shaking control
has to be re-run with the current firmware. The old one was measured while the loop claimed
400 Hz and ran at 158, and the round that did get recorded filled the log 22 times over
because every sample above 2 g was its own "impact". Both are fixed; the measurement is not
made yet.

Read it with `scripts/read-fall-log.sh` (dumps and decodes; addresses come from the ELF, not
from this file). Three counters decide it: `FALLS` must be 0 after shaking, and equal to the
number of drops after dropping.

**Facts that cost time in this session, not to be relearned:**

- The loop **cannot** be trusted to run at the rate it aims for. It measured **235 Hz** with a
  mean interval of 4249 µs and stalls of **63.75 ms** when the display flushes. Always pass
  the measured interval, never the intended one.
- An impact is **one event per episode**, reported when the bang ends with the peak it
  reached. One event per sample turned three seconds of shaking into 1430 log entries.
- A recording must carry its own timing (`recording::DTS`). The optimiser **deleted** that
  array until the writes became volatile — the recording would have claimed to be self-timed
  and carried nothing.
- The ring's unwritten slots read as zero, and a zero sample looks exactly like free fall.
  Analyse only `TOTAL` samples.
- A replug resets the board and loses the RAM log. A log that must survive belongs in BURAM.

## 2026-11-17 (night) — the bond across a reset, and where it stands

**State: pairing green; persistence green; reconnect after a reset still open.** Tree clean, gate PASS,
six commits. Full chain with every number: `docs/04-reference/BOND-ACROSS-RESET-2026-11-17.md`.

Fixed and measured tonight (all in `crates/efr32mg24-bluetooth-sys/src/psa.rs` unless noted):

1. `nvm3_readData` refuses a length larger than the object; the restore asked for header+MAX_KEY (73) against
   40-byte objects, so every read failed. Read `nvm3_getObjectInfo` first.
2. The restore took its "done" flag before checking the NVM3 handle — the first PSA call of a boot arrives
   before the stack opens the instance, so one silent attempt per boot and never again.
3. The retry flag was a function-local `static mut`: a separate variable per function in Rust, so the helper
   cleared nothing. Module scope now.
4. The stack names the key it wants (`bondingdb_psa_add_ecb_key` writes `0x48000 | type | (handle << 8)` into
   the attributes at offset 8, then imports); we handed out our own id. Honour the requested one.
5. An identifier names one key: a re-import under an existing id now replaces the slot instead of appending a
   second one (the lookup was answering with a stale key and the host cancelled the pairing).
6. The key id was stored inside the NVM3 object key, which is 20 bits: `0x48003` came back as `0x8003`. The id
   now travels in the object's payload.

Instrument fixes: the mailbox record was capped at 200 bytes and cut the fields that explained the failure
(512 now), and the host pairing step retries.

**Open:** after a reset the stack destroys two keys during initialisation (`del=2`, `dl=1`) and the lookups then
ask for `0x48003`, which the restore did not put back in the last runs. Next two measurements, one cycle each:
does that run's pairing ever import under `0x48003` (`latr=` shows the attributes of the last 16-byte import),
and what exactly does the boot delete (`dl=`)?

**Unattended work in place:** `scripts/ble-bond-cycle.sh` reproduces the whole cycle and logs to
`_tmp/ble-bond-cycle.log`; a cron runs it every three hours; an analysis dispatch for the identifier question
runs after the account window reopens (`scripts/run-bond-id-review.sh`, brief in `_tmp/review-bond-id/brief.md`).


---

## 2026-11-27 (noite) — duas revisões do Opus, e nove commits a fechá-las

**Estado:** `master` = `origin/master` = `2aca49a`, árvore limpa, gate PASS.

**What the reviews brought.** Two passes, archived with provenance in `docs/04-reference/OPUS-REVIEW-2026-11-27.md`
(24 findings, session `f65803bd`) and `docs/04-reference/OPUS-REVIEW-2-2026-11-27.md` (17 new, B1-B17, session
`052d4f81`, plus the three answers: production-ready, publication, next peripherals).

**Closed today** (each with a measured control, not an assertion):

| what was broken | commit |
|---|---|
| the gate ran host tests only under `libraries/*/` -- the HAL's 102 never ran | `a84d777` |
| the examples step printed `N examples` counting files and built fewer: radio 7->2, xiao 27->19, 15 in total | `863866e` |
| the `diag` feature did not compile (6 wrappers without docs, under `deny(missing_docs)`) | `863866e` |
| `i2c::I2c1` was public and unbuildable (4th instance of the class) | `60a3b48` |
| the generator archived Opus's report as if it were a module's measurement | `60a3b48` |
| `--resume` was being thrown away silently by the dispatch | `ceb9182` |
| the README said `I2C1` measured and "Nothing" unmeasured; another item's doc about `i2c_on`; a gate note lying about `ble_gatt` | `96c00b4` |
| a pin out of range reconfigured **PA12** in release (`debug_assert`) | `2aca49a` |

**Open, by risk x cost (from the second review):**
1. **B1** two `memory.x` files -- HAL 1472K, PAC 1512K; the consumer gets whichever the linker finds first. One layout, in the BSP.
2. **B3** the HAL imposes `critical-section-single-core` as a normal dependency (the PAC gets this right: dev-dependency).
3. **B2** `publish = false` exists in one crate only; the others can go out by accident.
4. **B13** no `rust-version`, no toolchain pin, no `Cargo.lock` -- "builds from the tarball" is not reproducible.
5. **f5/B5/f6** the ownership table is on paper (USART0/EUSART1/IADC0 handed out twice) and there is no pin type.
6. **f20** TX waits without a limit; swallowed timeouts.
7. **B7** `TIMER4` has only the control (not started); a boot with it counting is missing.
8. **f3/f7** `DMA` and `rtc::Rtc` remain unreachable from `Board`.

**Two method lessons, measured today and recorded in the code:**
- a check whose input is a hand-written constant is a false green -- my own counters check passed with "999 example
  targets" next to the script's name until the control caught it;
- a document *about* the tree is not a record *of* the tree -- the module README generator cited the review as a
  measurement; it now refuses documents whose name marks them as being about the tree.

**Pending from the operator:** the jumper **D9 (MISO, PA4) - D10 (MOSI, PA5)**, without which the three SPI masters cannot
hear each other (`hal_spi_masters` leaves no record and `hal_spi_loopback` shows `in=00..00`).

### 2026-11-27, early hours -- B1, B2, B3 and B13 closed

    ed3a61b  one `memory.x`, in the PAC, with 40 KB reserved for NVM3 (before: four providers, and the PAC's winning,
             so the reservation ignored in every image). New gate check: `scripts/check-one-layout.py`.
    0293cfc  `publish = false` in nine crates; 380b8a6  also in the PAC and the HAL, and the check now requires it in all.
             The operator's order: «nao ha publicacao ate que eu diga». Removing the line is the act of publishing.
    187c75b  the HAL stops choosing the `critical-section` provider; the choice moved to the applications (dev-deps of
             the examples and tests, dependency of the firmware). The gate refused three times and each refusal named
             who was living off someone else's choice.
    B13      `rust-version = "1.95"` in every package (what compiles today, not a guess) and `rust-toolchain.toml`
             pinning 1.95.0 + rustfmt/clippy/llvm-tools + thumbv8m.main-none-eabihf. `Cargo.lock` stays ignored on
             purpose: this is a workspace of libraries, and `cargo package` does not use it.

**Still open:** f5/B5/f6 (ownership on paper, pin without a type), f20 (TX without a limit), f3/f7 (DMA and `rtc::Rtc`
unreachable), f2 (~33 doc blocks not compiled), B4 closed but the pin type is still the underlying solution, and the
product firmware's 6 warnings.

### f6, option B -- plan decided, not started (2026-11-28)

The operator's decision: **B**. `Delay` stops owning the countdown; the board configures **one** SysTick and `delay_ms`
waits on it. No public signature changes, and the hazard dies at the root instead of being forbidden at the door.

Why it was not done this session: it is a rewrite of `crates/efr32mg2x-hal/src/delay/mod.rs` (210 lines, three paths --
`delay_ns`, `delay_us`, `delay_ms`) and it still carries a known, documented defect (`with_sysclk` says, measured
2026-11-12, that delays come out ~2.3x short; the experiment that would settle it is written in
`docs/04-reference/DELAY-CLOCK-DEFECT.md`). Doing both at once, at the end of a long session, is how drivers get left
half-done -- and this repository has paid for that.

The plan, for the next session:

1. `delay::init(syst, hz)` -- configures SysTick **once** (source = core, 1 ms reload; at 19 MHz that is 19,000 ticks, at
   39 MHz 39,000, both within 24 bits) and marks it with an `AtomicBool` so a second `init` is a verified no-op rather
   than a silent reconfiguration.
2. `Board::take()` calls `delay::init` once. `Board::delay()` returns a `Delay` **without** `SYST`: only the `Hertz`.
   `with_sysclk` stays as the path for those not using `Board`, with the same idempotence guarantee.
3. `delay_us`/`delay_ms` wait on 1 ms ticks (`COUNTFLAG`) instead of reloading `LOAD` on every call. `delay_ns` stays on
   `cortex_m::asm::delay` for < 1 ms.
4. Instrument: an example that creates **two** `Delay`s and measures the same interval through both, with the SYSRTC as
   witness; before B the second returns early; after B both measure the same. Control: the same example with one handle.
5. Green gate, and the example's header with the record of two boots.

### f20 -- the four exact sites, and the design it needs (2026-11-28)

Surveyed, not fixed. Four waits without a limit, all on the transmit path:

    crates/efr32mg2x-hal/src/eusart/mod.rs:207   write_byte  `while !status.txfl()`      -- the TX FIFO does not empty
    crates/efr32mg2x-hal/src/usart/mod.rs:185    write_byte  `while !status.txbl()`      -- same, USART0
    crates/efr32mg2x-hal/src/usart/mod.rs:334    flush       `while !status.txc()`       -- the last bit never leaves
    crates/efr32mg2x-hal/src/usart/mod.rs:289    flush_receiver                              -- same shape, on the RX side

A peripheral with the clock off, a mis-routed pin or a `TXENS` nobody set leaves the program there for ever, and the
caller has no way to know: `write_byte` returns `()`, `write` returns `()`.

The design this asks for, and why it is not one line:

1. `Error` gains `Timeout` (the USART enum already has it; the EUSART one needs the same);
2. `write_byte`/`write`/`flush` return `Result<(), Error>`, with the limit derived from the baud: cycles per frame
   times the FIFO size, with a declared margin, counted in `spin_loop` -- not in time, so as not to depend on the SysTick
   that `delay` now holds;
3. the examples that write handle the error (most can use `let _ =`, but instruments must put it in the record -- a
   silent timeout is the defect all over again);
4. instrument: clear `CLKEN0.USART0`, write 8 bytes, require `Err(Timeout)` with the cycles spent in the mailbox; the
   control is the same write with the clock on, which must return `Ok` and the 8 bytes on the wire.

Step 2 changes public API in two modules and touches every example that writes -- it is the size of `f5`, which is why
it is not done after `f6` in the same session.
### f20, the instrument: one attempt, one measured negative result (2026-11-28)

    tx-timeout: control=240 written=240 refused_at=240 of=240      FAIL

The idea was to close the block on itself with `CFG0.LOOPBK` and never drain the receiver: the RX FIFO fills, the
transmitter has nowhere to put the next frame, `TXFL` stops clearing, and `write_byte` returns `Timeout`. Measured:
**no**. 240 bytes went through without a single refusal, with and without draining. The loopback on this part does not
apply back-pressure to the transmitter -- the RX overflows (which is what `hal_usart_link` measures from the other
side) and the TX keeps accepting.

Consequence for the instrument: the `Timeout` path is only reachable by turning the block's clock off or by never
setting `TXENS`, and neither is reachable through the public API. The two options already written stand:

  a) the example writes to the PAC directly -- which breaks the rule that no caller names `pac::*`;
  b) the HAL grows an explicit hook, `#[cfg(feature = "test-hooks")]`, that hands out an EUSART/USART with the clock
     off. Ugly, honest, and outside any product binary.

The attempt's example is in `_trash/tx-timeout-instrument-2026-11-28/hal_tx_timeout.rs` -- it does not stay in the tree
failing, and it is not deleted either: it is the proof that the obvious path does not exist.

### f20, second attempt through the hook: no record either (2026-11-28)

Reversed order, as Sonnet proposed and as the first attempt asked for: `eusart0_async` builds the driver **with** the
clock on, and only afterwards does the hook clear `CLKEN1.EUSART0`.

    no complete record after 12 attempts; last magic seen: 00000000

Two runs, same answer. The constructor no longer blocks (that is the hook), so what fails now is after it: a write to
`TXDATA` in a block without a clock is, very probably, a barred access that faults -- and the program has no fault
handler that writes the mailbox, so `panic_halt` leaves no trace at all. The hypothesis is testable: a `HardFault`
handler recording `magic`+`CFSR` in the mailbox would say whether it is a fault or a wait.

What this establishes, measured twice: **the `Timeout` path is not reached by turning the clock off**, neither before
nor after configuring. The remaining exits:

  a) not setting `TXENS` in `CTRL` -- the transmitter is on but not enabled, and `TXFL` does not clear. This needs no
     hook at all if `Config` can say "do not enable the transmitter", which is public API rather than a hook;
  b) a `HardFault` handler that writes to the mailbox, in case the barred access is the mechanism -- more expensive, and
     only worth it after (a), which is the path that describes the real defect (a `TXENS` nobody set is what happens to
     whoever assembles the peripheral by hand).

Third negative result in a row on this subject. The instrument does not stay in the tree failing: the example is
written, the hook behind `test-hooks` is documented, and neither claims a measurement that did not happen.

### f20 -- the full record, and the test that is still missing (2026-11-28)

`docs/04-reference/F20-TX-TIMEOUT-INSTRUMENT-2026-11-28.md` gathers what was paid for: the defect with its lines, the fix
(`9621f31`), the **four instruments that measured nothing** with each one's literal record, what is established and what
is not, and the test the next session tries first.

The missing test is cheap and is the only one not yet done: write the mailbox **in stages** (after `Board::take`, after
the constructor, before the first write, after the cycle). The last stage present is where the program stops, and that
turns "no record" into a line number -- which four blind iterations did not buy.

The dispatch to Sonnet came back empty because of the script (a read-only session, without
`--permission-mode acceptEdits`); the fix is written in section 7 of the document.

---

# Session 2026-11-28 -- state to resume from

> **Superseded.** This section was written mid-session and has been carried to the top of the file (see
> *Session 2026-11-28 (night)*) and to `docs/04-reference/SDK-PARITY-AUDIT-2026-11-28.md`. It is left in place
> only so a reader arriving from an older link is not silently handed a stale HEAD.

## Where the tree is

    HEAD c344432 | tree clean | master = origin/master | gate PASS
    HAL: 105 host tests | usart-core: 10 + 3 | board on lnx, free

## What was done and proven (in order)

    748a65d  delay with two handles, tick free, record on the board
    9621f31  the four transmit waits with a limit and `Error::Timeout`
    e40d319  the four instruments that measured nothing, documented
    c344432  `flush` asks whether anything is pending (it was my bug: TXC is 0 after reset),
             per-instance limit (`cores::usart::tx_spins`), `Eusart::flush` returning Result,
             hooks corrected to `CMD.TXDIS` (`clear_bit` wrote a zero and did nothing)

    External review by Opus of this: `docs/04-reference/OPUS-REVIEW-F20-2026-11-28.md`
    (verbatim, with provenance). The four negatives: `docs/04-reference/F20-TX-TIMEOUT-INSTRUMENT-2026-11-28.md`.

## What is missing, in order, with the lines

1. **SPI -- the only real defect still open** (Spi0's `flush` wedges a bus that has not transferred yet):
   `spi/mod.rs:214`, `:376`, `:509` (`transfer_byte`, two waits each: TXBL and RXDATAV, with no limit);
   `spi/traits.rs:34` and the Spi1/Spi2 twins (`flush` with no limit).
   Pattern proven today: a `tx_spins: u32` field per struct, initialised from
   `cores::usart::tx_spins(clock_hz, baud, 16)`; the waits count against `self.tx_spins` and return
   `Error::Timeout`; `flush` gains the `tx_pending` that USART and EUSART already have.
   **Do not attempt this by regex**: the file has three structs, three constructors and three bodies that are not the
   same -- which is how `board.rs` was broken twice today. Read and edit by hand, block by block.
2. **17 cycles that bound and then throw the timeout away**:
   `eusart:126/156/185` | `pcnt:114/193` | `pwm:106` | `timer:120` | `sysrtc:373/465/486` |
   `board:1162/1263/1487/1535` | `i2c:260`.
3. **A `HardFault` handler** in the mailbox's common module, recording CFSR/HFSR/BFAR/PC: the runs that left no record
   were probably faults, not hangs.
4. **Drop the `test-hooks` feature** (Cargo features merge across the whole tree: "never in a product" cannot be
   enforced). The injection moves into the example, with an `unsafe` write to the PAC and a safety comment.
5. **The f20 instrument**, now that `TXDIS` works: one boot and the sequence
   `flush->Ok`, `TXDIS`, record `txens=0`, write until it refuses, `flush->Timeout`, `TXEN`, `flush->Ok`.
   The example is in the tree with `required-features = ["rt", "test-hooks"]` and its header still describes the old
   hook (`eusart0_unclocked_for_test`) -- correct the text when item 4 makes it obsolete.

## Discipline this session paid to learn

- `CMD` acts only on bits written as **1**: `clear_bit()` is a zero and does nothing. `TXDIS` is the bit.
- `STATUS.TXC` is **0** after reset: a `flush` that only looks at it returns `Timeout` on a fresh port.
- `open(p,"w").write(open(p).read()...)` **truncates the file before reading it** -- which is how `board.rs` ended up
  with 0 lines. Use `patch`, or read into a variable first.
- A commit with `-F <file>` and a heredoc at the same time: the heredoc goes nowhere and `-F` fails.
