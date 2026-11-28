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

## P8 — The HAL is a board crate

- **Severity**: major (usability: this is the finding behind the operator's "alguem sem muita duvida").
- **What**: the only way in is `Board::take()`, which takes the chip's `Peripherals` singleton. A product with its own
  board support cannot construct the drivers without giving up the PAC singleton, and RTIC cannot be used at all.
- **Measured**: `Board::core_peripherals()` returns the core peripherals (R19's first half), which proves the shape but
  not a fix.
- **Would settle it**: drivers constructible from a peripheral + a clock value + a claim token, with `Board` as one
  convenient façade over that -- and one example that builds a driver without a `Board`.

## P9 — False or stale SAFETY notes

- **Severity**: major (a SAFETY note that is wrong teaches the next reader the wrong thing).
- **What**: at least one was found during this work -- `pin.rs` claimed `DOUT` had no atomic window, which is a claim
  about the SVD presented as a claim about the silicon, and the silicon has the window (`p=1 s=1 c=1 n=1`). The audit
  that produced this list did not re-read every note.
- **Would settle it**: a pass over every `// SAFETY:` in the crate, each one either backed by a measurement in
  `docs/04-reference/` or rewritten as what it actually knows.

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

---

## How this list is used

The operator decides when an analysis pass runs and with which model. When it does, hand over **this file** and
`docs/04-reference/PRODUCTION-READINESS-REVIEW-2026-11-28.md` (the previous outside review, verbatim, 34 findings) --
the first says what is still open, the second what an outside reader found before. Entries here that the analysis
closes move to the queue with their commit; entries it adds come back into this file.

Nothing on this list is dispatched, published or sent anywhere by an agent. The list is a document.
