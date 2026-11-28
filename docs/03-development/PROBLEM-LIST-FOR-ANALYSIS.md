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
