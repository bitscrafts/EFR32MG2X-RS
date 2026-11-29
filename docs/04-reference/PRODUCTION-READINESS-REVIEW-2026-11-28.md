# Production readiness review, outside eyes, 2026-11-28

Provenance, because a review is evidence and evidence has a chain:

    model      claude-opus-5-5, 90 turns, exit 0
    dispatch   scripts/analysis-dispatch.sh, brief of 7 282 bytes, ALLOW_WRITE=/projects/_tmp/efr32mg24-rs/prod-review/findings.md
               -- outside the repository under review, which the script refuses to do otherwise
    session    4ab15887-6d05-4a7f-98b3-d889fbb50655 (resumable)
    log        /projects/_tmp/efr32mg24-rs/prod-review/dispatch-20261128T115133Z.log
    result     34 findings: 6 blocker, 21 major, 4 minor, 2 note; 104 `file:line` citations

The body below is verbatim. **It is a proposal, not a verdict**: nothing in it has been applied without being checked
against the code or the board first, and the section `## wrong premises` is where the review corrects the map it was
given. What has already been verified and closed in this repository, with its own measurement, is named in
`USABILITY-BASELINE-2026-11-28.md` and in the commit messages it refers to.

## What the review says about publishing

Quoted from its closing section, because it answers the question that produced it:

> none of the known open items you listed needs to block 0.1.0, as long as the README names them. What should block is
> mostly new: recent changes, and evidence recorded before the code it vouches for.

## The body

# Production readiness review: efr32mg2x-hal 0.1.0 (tree at b0d17ca, 2026-11-28)

Read-only review. Nothing was built, flashed or run. Findings appended as established.

## Delay::new never starts SysTick, so delay_ms loops for ever
where: crates/efr32mg2x-hal/src/delay/mod.rs:85, crates/efr32mg2x-hal/src/delay/mod.rs:190-195, crates/efr32mg2x-hal/docs/crate-doc.md (Quick Start), crates/efr32mg2x-hal/src/lib.rs:41-63
severity: blocker
what: Since 480e9cb (2026-11-28, "option B") `delay_ms` only counts `COUNTFLAG` wraps of a tick it assumes is running (`while !self.syst.has_wrapped() {}`, no bound). `Delay::with_sysclk` arms that tick through `configure_once`; `Delay::new(SYST, &FrozenClocks)` -- the public constructor, and the one the crate's own Quick Start in `lib.rs` uses -- only calls `set_clock_source` and never sets a reload or enables the counter. A consumer following the front page gets a `delay_ms(1000)` that never returns. `delay_us`/`delay_ns` on the same handle spin on `get_current()` of a stopped counter: `start - value()` stays 0, also for ever.
why: This is wait class (a) in the crate's most basic primitive, reached from the first code block a stranger copies. No example uses `Delay::new` (all go through `Board::delay`), so the gate builds it and nothing runs it -- the instrument that would catch it does not exist.
fix: Make `new` delegate to `with_sysclk(syst, clocks.sysclk().0)`; add a bound (or at least a `debug_assert!(syst.is_counter_enabled())`) in `delay_ms`; make the Quick Start a `Board::take()` example since that is the only path the crate measures.
confidence: high

## Delay after free(), or after any SysTick reprogramming, hangs; the delay record predates the code
where: crates/efr32mg2x-hal/src/delay/mod.rs:41, crates/efr32mg2x-hal/src/delay/mod.rs:58-66, crates/efr32mg2x-hal/src/delay/mod.rs:131, crates/efr32mg2x-hal/examples/hal_delay_clock.rs:182-194, docs/04-reference/DELAY-MEASURED-2026-11-27.md:16
severity: blocker
what: `CONFIGURED` is a process-wide latch set on the first `with_sysclk` and never cleared. `Delay::free()` returns the `SYST` to the caller; anything the caller then does to it (disable, new reload -- exactly what `hal_delay_clock.rs:108-141` does) is invisible to the latch, and the next `Delay::with_sysclk` skips configuration and waits on a stopped or mis-reloaded counter. `hal_delay_clock` itself does this: `algorithm_ms` ends in `disable_counter()`, then `Delay::with_sysclk(syst, hz1)` and `delay.delay_ms(200)` -- on the current tree that hangs. The recorded `delayclk: ok=1 ... x=401171 ex=2` is from 2026-11-27, before 480e9cb; its control `x` (a `Delay` told 2x the clock must take 2x as long) cannot hold any more, because `delay_ms` no longer uses `sysclk` at all.
why: The record cited as the delay's evidence measures code that no longer exists, and its control would now fail (or the run never ends). The project rule "an instrument that cannot fail is not evidence" has the dual here: evidence from before the change is not evidence for after it.
fix: Have `free()` clear `CONFIGURED` (and disable the counter), or have every constructor check `is_counter_enabled()` and the reload value and reconfigure when they differ. Re-run `hal_delay_clock` and replace the control `x`, which tests a property the new design removed.
confidence: high

## Sub-millisecond delays return early whenever they straddle a SysTick reload
where: crates/efr32mg2x-hal/src/delay/mod.rs:117-126
severity: major
what: `spin_ticks` computes `(start - value()) & 0x00FF_FFFF` as if SysTick were a free-running 24-bit counter. It is not: since option B it reloads to `ticks_per_ms(sysclk)` (19 000 at 19 MHz). When the counter passes zero during the wait it jumps from 0 to 19 000, `start - value()` goes negative, the mask turns it into ~16.7 M, the comparison `< ticks` is false and the wait exits. The probability that a `delay_us(n)` returns early is n/1000 -- a `delay_us(500)` is short half the time, by up to 500 us.
why: `delay_us`/`delay_ns` are what the bit-banged I2C, sensor power-up and BME680 heater timings use through `DelayNs`. A wait that returns early is a wait class (b): success with the hardware not ready, intermittent, and invisible to the 100 ms-scale delay instrument (`u1=100010` goes through `delay_ms` first).
fix: Compute elapsed modulo the reload: `let elapsed = if now <= start { start - now } else { start + reload + 1 - now };` and accumulate across wraps; host-test it in a core crate with a counter that reloads at 19 000.
confidence: high

## SysTick reload is fixed at the first clock and never follows a boost or crystal switch
where: crates/efr32mg2x-hal/src/delay/mod.rs:58-66, crates/efr32mg2x-hal/src/board/mod.rs:1337-1360, crates/efr32mg2x-hal/src/board/mod.rs:1000-1020
severity: major
what: `configure_once` writes `reload = sysclk/1000` once. `Board::delay` takes care to pass `self.clock_hz()` (its own comment cites the 2.46 s-for-5 s defect this caused before), but after `boost_to_80_mhz` or `select_hfxo` the latch is already set, the reload stays at the 19 MHz value and every `delay_ms` is 1000/4.2 = 238 us long. `delay_us` uses the new `sysclk` and is right, so the two units disagree inside one handle.
why: The exact defect the board comment says was closed (wrong "by exactly the ratio of any boost") is back, silently, and only for the millisecond path. A product that boosts for its DSP loop has every timeout in ms shortened.
fix: Store the configured reload with the latch (an `AtomicU32` of the Hz in force) and reconfigure in `with_sysclk` when it differs; or have `apply_hfrco_cal`/`select_hfxo` reprogram the reload.
confidence: high

## Arming a compare disarms the overflow interrupt, and the 64-bit tick then loses 36.4 h per wrap
where: crates/efr32mg2x-hal/src/sysrtc/mod.rs:516-524, crates/efr32mg2x-hal/src/sysrtc/mod.rs:490-495, crates/efr32mg2x-hal/src/sysrtc/mod.rs:564-578
severity: blocker
what: `enable_overflow_interrupt` sets `WRAPS_ARE_COUNTED = true` and ORs `OVF` into `GRP0_IEN` (its comment: "OR, not store: ... must not disarm it"). The other direction is not protected: `schedule_at` does `wr(GRP0_IEN, GRP0_CMP0)` and `schedule_at_global` does `grp0_ien().write(|w| w.bits(GRP0_CMP0))` -- both *store*, clearing `OVF`. After the first alarm the overflow vector is dead, `WRAPS_ARE_COUNTED` still says the interrupt owns the high word, the polling path is retired, and at the next wrap `now_wide()` jumps back 2^32 ticks. `schedule_at_global` is exactly what the Embassy time driver calls on every alarm (`xiao-mg24-bsp/examples/embassy_driver_systrc.rs:69`).
why: The product is a battery sensor meant to run for weeks: at 36.4 h its monotonic clock goes backwards, every Embassy timer computed against it is either fired at once or never, and nothing reports it. `hal_sysrtc_wrap` measures the wrap with `enable_overflow_interrupt` and no subsequent `schedule_*`, so it cannot see this.
fix: Make both `schedule_*` read-modify-write `GRP0_IEN` (`| GRP0_CMP0`) inside a critical section, or keep a single `ien_mask()` that ORs in `OVF` when `WRAPS_ARE_COUNTED`; extend `hal_sysrtc_wrap` to schedule one alarm *after* arming the overflow and then cross a wrap with `set_counter(0xFFFF_FF00)`.
confidence: high

## 64-bit tick read is torn against the overflow interrupt
where: crates/efr32mg2x-hal/src/sysrtc/mod.rs:146-155, crates/efr32mg2x-hal/src/cores/sysrtc.rs:125-127, crates/efr32mg2x-hal/src/sysrtc/mod.rs:457-472
severity: major
what: With the overflow interrupt armed, `now_wide_from` reads `CNT` first and `WRAPS` second and concatenates them (`wide_from_wraps` is a plain `(wraps << 32) | counter`). If the wrap happens between the two reads, or if the caller runs with interrupts masked / from a handler of equal or higher priority so the OVF handler has not yet run, the result is off by 2^32 ticks in either direction (counter just before wrap + already-incremented `WRAPS` = +36.4 h; counter just after wrap + not-yet-incremented `WRAPS` = -36.4 h). The standard fix (read wraps, read counter, re-read wraps, or check the pending `OVF` flag) is absent, and the host test of `wide_from_wraps` cannot see it because it is a pure concatenation.
why: Embassy calls `now()` from its timer queue inside critical sections; a time driver that can return a value 36 h off once per 36 h is the class of defect that only shows on a deployed device.
fix: In a critical section: `w1 = WRAPS; c = CNT; if IF.OVF pending && c < HALF { w1 += 1 }` (the nRF/embassy-stm32 RTC pattern); put that decision in `cores::sysrtc` with a host test for both edges.
confidence: high

## SYSRTC sync waits give up silently and the operation proceeds
where: crates/efr32mg2x-hal/src/sysrtc/mod.rs:371-379, crates/efr32mg2x-hal/src/sysrtc/mod.rs:464-470, crates/efr32mg2x-hal/src/sysrtc/mod.rs:485-491
severity: major
what: `wait_sync` and its two copies in the global accessors spin 200 000 times on `SYNCBUSY` and then `break` -- no error, no flag -- and the caller goes on to read `CNT` or write `CMP0VALUE`. The doc comment says "The bound turns a missing clock into a visible fault instead of a hang", but nothing becomes visible: `now()` returns whatever `CNT` holds and `schedule_at` writes a compare the hardware may ignore while busy. The vendor's reference manual is the one cited for "the next access is either ignored or stalls the bus".
why: Class (b): an alarm that was never armed returns as if armed, and a sleeping product never wakes. The project's own records of this shape (PCNT `CMD` never completes) were found exactly because the wait reported.
fix: Return `Result<(), SyncTimeout>` from `wait_sync`, propagate it from `now`/`schedule_at`/`set_counter` (or latch a sticky `SYNC_FAILED` flag readable by the caller if the signatures must stay infallible for the Embassy driver).
confidence: high

## Board hands out the IADC with its clock possibly not running, after a bounded wait that is thrown away
where: crates/efr32mg2x-hal/src/board/mod.rs:1490-1498, crates/efr32mg2x-hal/src/board/mod.rs:1538-1546, crates/efr32mg2x-hal/src/clock/sources.rs:175-185
severity: major
what: `Board::converter` and `Board::run_hfrcoem23` (used by `Board::adc`) wait up to 1 000 000 spins for `HFRCOEM23.STATUS.RDY` and then `break` and continue: `IADCCLKCTRL` is pointed at the oscillator and `Ok(..)` is returned. The board's own doc for `adc()` records what happens next: "an IADC whose `IADCCLK` points at a stopped HFRCOEM23 faults on the first `CTRL` write". `clock::sources` (line 175-185) already has the same wait done right, returning `Error::HfrcoEm23NotReady`, and the board does not call it.
why: A hard fault inside `Adc::new` on a cold or marginal part, with `Ok` never having had a chance to be `Err`. The other four HFRCOEM23 waits in `board.rs` (246, 1056, 1073, 1143) do return `false`/`None`; these two are the exception, and they are on the microphone path.
fix: Replace both inline loops by the `clock::sources` function and map its error to `Handout::Driver(..)`.
confidence: high

## DMA transfer guard is unsound under mem::forget: safe code can make the LDMA write freed memory
where: crates/efr32mg2x-hal/src/cores/dma.rs:33-79, crates/efr32mg2x-hal/src/dma/mod.rs:310-320, crates/efr32mg2x-hal/src/dma/irq.rs:183-230, crates/efr32mg2x-hal/src/dma/linked.rs:179
severity: blocker
what: `Transfer<'a, T, C>` borrows `&'a mut [T]` and relies on `Drop` to stop the channel ("`Drop` stops the channel before the borrow ends" is the SAFETY argument). `core::mem::forget(transfer)` is safe Rust; it ends the borrow without running `Drop`, and with the circular descriptor `start_peripheral_to_memory` programs, the LDMA keeps writing into a buffer that may now be a different stack frame. This is the exact soundness hole `embedded-dma`'s `'static`/`StableDeref` buffer bounds exist to close (and the one the "leakpocalypse" taught `std::thread::scoped`). The same pattern backs `irq::Pending` and `transfer_chain`. Separately, `Transfer::buffer()` hands out `&[T]` while hardware writes the same bytes, which is a data race in Rust's memory model.
why: A published crate with a safe function that lets a caller corrupt the stack without `unsafe` is unsound, and will be filed as such (RUSTSEC-class) the week it is published; the microphone/streaming path this crate is for is precisely the circular, long-lived case.
fix: Require `B: embedded_dma::WriteBuffer + 'static` (or `&'static mut [T]`) for any transfer that can outlive a call, keep the borrowed form only for the blocking `transfer()` that waits for completion before returning, and have `buffer()` return a volatile/copying view.
confidence: high

## A program using Board cannot obtain the DMA controller
where: crates/efr32mg2x-hal/src/dma/mod.rs:157-159, crates/efr32mg2x-hal/src/dma/mod.rs:171, crates/efr32mg2x-hal/src/board/mod.rs:22-27
severity: blocker
what: `Dma::take()` is `pac::Peripherals::take().map(|dp| Self::new(dp.ldma_s))` -- it consumes the *whole* PAC singleton and drops every other peripheral. `Dma::new` needs a `pac::LdmaS`, which in a `Board` program is held privately inside `Board.dp`; `Board` has no `dma()` hand-out. So `Board::take()` then `Dma::take()` returns `None`, and the other order makes `Board::take()` return `None`. The three DMA examples (`hal_dma_stop`, `hal_dma_link`, `hal_dma_irq`) all use `Dma::take()` *instead of* a board, which is why the gate never saw it.
why: The product path is "IADC microphone over LDMA plus an I2C sensor plus sleep" -- all of which except DMA come from `Board`. The two halves cannot coexist in one program through the public API; the only way is `steal()`, which the project rules call a HAL that failed.
fix: Add `Board::dma(&self) -> Result<Dma, Handout<()>>` with a `Slot::Ldma`, and make `Dma::take` private or remove it.
confidence: high

## Dma::channel0 hands out unlimited Channel<0> values; only channel 0 exists
where: crates/efr32mg2x-hal/src/dma/mod.rs:204-209, crates/efr32mg2x-hal/src/dma/mod.rs:125-128
severity: major
what: `channel0(&mut self) -> Channel<0>` returns an owned value with no lifetime tied to `Dma`, so the `&mut` borrow ends at the call and a caller can mint as many `Channel<0>` as it likes and start two transfers on one channel. The struct doc says it "provides access to all 8 DMA channels"; there is no `channel1..7`. Free functions `trigger/channel_busy/channel_enabled(channel: u8)` compute `1 << channel` with no range check (debug panic at >= 32, silent wrong channel at 8..31 in release).
why: The type-state the docs advertise ("compile-time channel number validation") is not enforced at the one point it matters, and the doc claim of eight channels is false.
fix: Return all channels once from a `split()` (`Channels { ch0, .., ch7 }`), or tie `Channel<'d, N>` to `&'d mut Dma`; take a `Channel<N>`-typed or `ChannelId` argument instead of `u8` in the free functions; correct the doc.
confidence: high

## The microphone is not streamed over LDMA; the claim is in CLAUDE.md, the maturity record and the brief
where: crates/efr32mg2x-hal/src/microphone.rs:22-27, crates/efr32mg2x-hal/src/microphone.rs:350-455, docs/04-reference/HAL-MATURITY-2026-11-25.md (table row `dma`)
severity: major
what: `microphone.rs` says it outright: "Why single conversions ... The DMA path belongs later, next to the streaming work." `capture_window`/`sample`/`read_paced` poll `SINGLEFIFODV`; there is no LDMA in the file. Yet `CLAUDE.md` ("16 kHz audio streaming via LDMA"), the maturity table ("LDMA streams the microphone (`hal_mic_level` PASS)") and the brief's product path all describe it as done.
why: A 0.1.0 whose top-level description of its flagship sensor path is false is "silently partial", the one thing sub-question 7 says is not publishable. A polled 16 kHz capture also keeps the core in EM0 and is incompatible with the sleep budget of the product.
fix: Either implement IADC-FIFO -> LDMA (after the DMA soundness and hand-out fixes above), or correct every statement to "polled single conversions; LDMA streaming not implemented" and list it under "absent".
confidence: high

## Converter is Copy, so the ADC claim table is bypassed by a copy
where: crates/efr32mg2x-hal/src/microphone.rs:37-40, crates/efr32mg2x-hal/src/microphone.rs:53, crates/efr32mg2x-hal/src/board/mod.rs:1478-1511
severity: major
what: `Board::converter()` claims `Slot::Adc` once and returns a `Converter`, which is `#[derive(Clone, Copy)]` around a `&'static` IADC register block. `let a = board.converter()?; let b = a; a.microphone()?; b.microphone()?;` gives two `Microphone<'static>` driving one converter, both reconfiguring `SINGLE`/`TIMER` under each other. The board's ownership argument ("a second request for the same peripheral is refused by name") is defeated by the type it hands out.
why: The claim table is the crate's whole ownership story (`cores::slots`, `hal_one_of_each`); one `Copy` derive makes it advisory for the converter that the product uses most.
fix: Drop `Clone, Copy` from `Converter`; `microphone(self)` already consumes it.
confidence: high

## Adc::read_on reads SINGLEDATA without popping the FIFO, so the next read returns before its conversion
where: crates/efr32mg2x-hal/src/adc/mod.rs:238-250, crates/efr32mg2x-hal/src/adc/mod.rs:289-300
severity: major
what: `read` waits for `SINGLEFIFODV` and pops `SINGLEFIFODATA`; `read_on` waits for the same `SINGLEFIFODV` but reads `SINGLEDATA`, which does not pop the FIFO. After the first `read_on`, `SINGLEFIFODV` stays set, so every later `read_on` (or `read`) exits its wait immediately and returns the previous result (or a FIFO entry from an older conversion) while the new one is still in flight; after four, the FIFO overflows. The recorded proof for the ADC (`hal_adc_read`: `gnd=0 ch0=0`) cannot fail on this: both channels read 0 whatever the timing, and it uses `read`, not `read_on`.
why: Class (b): a reading is returned as fresh that is one conversion stale. For a sensor sampling a slowly changing voltage it is invisible; for anything multiplexed across pins it returns the *previous pin's* value.
fix: Read `singlefifodata()` in `read_on` (as `read` does). An instrument that can fail: two `read_on` calls on different known inputs (internal `Gnd` then `Avdd/4`), asserting the second is not the first.
confidence: medium (relies on IADC SINGLEDATA not popping the FIFO, per RM 22.5; one board read of `SINGLEFIFOSTAT` after a `read_on` settles it)

## Async I2C never registers a waker: it only works under a busy-poll executor, and hangs under Embassy
where: crates/efr32mg2x-hal/src/i2c/async_impl.rs:107-163, crates/efr32mg2x-hal/src/i2c/async_impl.rs:165-180, crates/efr32mg2x-hal/examples/hal_i2c_async.rs:13,77-83
severity: blocker
what: `Until::poll` returns `Pending` and discards `cx` (`let _ = cx;`, "the interrupt wakes it"). `on_interrupt()` returns the flags and wakes nothing; there is no `AtomicWaker` anywhere. The future therefore completes only under an executor that re-polls every task after any `wfi` -- which is what the example's fifteen-line `Waker::noop()` + `wfi` `block_on` does. Under `embassy-executor` (which this project ships a SYSRTC time driver for), a task that returns `Pending` without its waker stored is never polled again: the transaction hangs for ever. The doc comment on `Until` says "The bound ... counts how many times the task was woken ... so that a lost interrupt becomes a visible error"; there is no such counter in the struct.
why: `embedded_hal_async::i2c::I2c` is a contract with every async driver crate on crates.io, and those run on Embassy/RTIC. A 0.1.0 that implements the trait so that it deadlocks on the dominant executor is worse than one that does not implement it. The record (`i2c-async: who=0x6a pending=23 irq=12 wfi=12`) is real but only for the toy executor.
fix: Add a `static I2C0_WAKER: AtomicWaker`; `poll` does `I2C0_WAKER.register(cx.waker())` before arming; `on_interrupt` calls `I2C0_WAKER.wake()`. Either implement the promised wake-count bound or delete the sentence. Re-measure with embassy-executor.
confidence: high

## Async I2C clears a latched event before arming it, which can lose it
where: crates/efr32mg2x-hal/src/i2c/async_impl.rs:126-159
severity: major
what: `poll` checks `ready` (reads `STATUS`/`IF`), then writes the event's bit to the `IF_CLR` window, then arms `IEN`. For level-like conditions (`TXBL`) that is harmless because `IF` re-asserts. For latched events (`MSTOP`, `START`, `NACK` handling via `IF`), an event that arrives between the `ready` read and the clear is erased and the wait never completes -- class (a), with no bound to turn it into an error.
why: The window is a few cycles, so it shows up as a rare, unrepeatable hang in the field, the hardest class to diagnose.
fix: Arm first, then re-check `ready` and return `Ready` if it became true (the arm-then-recheck pattern); clear only in `on_interrupt`.
confidence: medium (depends on which waits are fed by latched `IF` bits; the predicate code at the `put_byte`/stop call sites settles it)

## The library exports unmangled global symbols with generic names, and debugging counters in its public API
where: crates/efr32mg2x-hal/src/i2c/async_impl.rs:61-80, crates/efr32mg2x-hal/src/i2c/async_impl.rs:82-98
severity: major
what: `#[used] #[no_mangle] static WAITS_TXBL / WAITS_TXC / LAST_STATUS / LAST_IF / LAST_WAIT` are exported as C symbols from a library crate so they can be found with `nm` during bring-up; `waits()` and `last_state()` publish them as API. Any other object in the link (a vendor C library -- the RAIL/Bluetooth blobs this project links -- or a second crate doing the same) that defines `LAST_STATUS` is a duplicate-symbol link error, or worse a silent alias with `--allow-multiple-definition`.
why: `#[no_mangle]` in a library is a global namespace claim on every downstream binary; generic names make the collision likely, and bring-up scaffolding in a public API becomes semver surface at 0.1.0.
fix: Drop `#[no_mangle]` (keep `#[used]`; `nm` still finds the mangled symbol, or prefix them `EFR32MG2X_HAL_I2C0_*`); move `waits`/`last_state` behind `#[doc(hidden)]` or a `diagnostics` module documented as unstable.
confidence: high

## EdgeWatch::bind keeps the debug_assert that set_mode was fixed for, so a bad pin rewrites another channel in release
where: crates/efr32mg2x-hal/src/pin/mod.rs:323-327, crates/efr32mg2x-hal/src/board/mod.rs:1394-1426
severity: major
what: `set_mode` was changed from `debug_assert!` to `assert!` after an outside review found `output_on(Port::A, 20, ..)` silently rewrote PA12 in release builds (`pin.rs:59-65`). `EdgeWatch::bind`, reached from the public `Board::watch_edges`/`count_edges`, still has `debug_assert!(pin < 16)` and then computes `shift = 4 * (channel % 8)` and `bit = 1 << channel`: in release, `watch_edges(Port::A, 20, ..)` arms bit 20 of `EXTIRISE` (not a channel) and writes `EXTIPSEL`/`EXTIPINSEL` nibble 4 -- channel 4's binding, belonging to someone else. Port B/D pin > 7 is not refused either.
why: The same silent-corruption class the crate already paid for, reopened one function away; the gate builds `--release`, so the assertion is never compiled in.
fix: Call the same range check `set_mode` uses (`mode_shift` already asserts) and document the panic under `# Panics` on `watch_edges`/`count_edges`/`output_on`/`input_on`.
confidence: high

## Pins are not owned: any number of handles on any pin, from Board and from a free function that needs no Board
where: crates/efr32mg2x-hal/src/board/mod.rs:1366-1392, crates/efr32mg2x-hal/src/board/mod.rs:1561-1563, crates/efr32mg2x-hal/src/pin/mod.rs:67-105
severity: major
what: `Board::output_on/input_on/i2c_on/watch_edges(port, pin)` take a run-time `(Port, u8)` and claim nothing: two `Output`s on one pin, an `Output` on the pin `route_i2c0` just made open-drain SCL, or an `input_on` that turns the microphone's PC8 power pin into an input are all accepted. `pub fn i2c_static(bus)` builds a bit-banged I2C master on any pins with no `Board` at all -- callable before `Board::take()` and from any crate. The peripheral claim table (`cores::slots`) stops at peripherals; the pins they are routed to are free for all.
why: For a product the visible failure is an I2C bus that stops working because an LED driver was configured on the same pin -- no error anywhere. The project's own ownership principle ("the HAL hands out what it owns") is not applied to the resource that conflicts most often.
fix: Minimum for 0.1.0: a 64-bit pin claim table in `Board` alongside `Slots`, with `output_on` etc. returning `Result<_, Handout<()>>` and `route_*` claiming their pins; make `i2c_static` take `&Board` (or `pub(crate)`). Type-level pins (`Pin<PA, 5, Mode>`) can wait, and the README should say so.
confidence: high

## GPIO mode and edge-select read-modify-writes are not interrupt-safe
where: crates/efr32mg2x-hal/src/pin/mod.rs:84-105, crates/efr32mg2x-hal/src/pin/mod.rs:153-166, crates/efr32mg2x-hal/src/pin/mod.rs:329-400
severity: minor
what: `Output::set/toggle` put the `DOUT` read-modify-write in `critical_section::with` with a careful note on why. `set_mode` (MODEL/MODEH), `Output::new` (`read_dout`/`write_dout`), `EdgeWatch::bind` and `set_edges` (`EXTIRISE`/`EXTIFALL`/`EXTIPSEL*`, `IEN`) do the same kind of read-modify-write on registers shared by eight or sixteen pins, outside any critical section. An interrupt that configures or toggles a pin on the same port between the read and the write loses its change.
why: Silent and timing-dependent; the kind of thing that appears when a GPIO ISR reconfigures a wake pin while `main` brings up a sensor.
fix: Wrap them in a critical section, or better use the Series 2 SET/CLR alias windows (`+0x1000`/`+0x2000`) which make single-bit set/clear atomic -- see the wrong-premises note on `DOUTSET`.
confidence: medium

## The comparator cannot wake the part: ACMP has no interrupt or edge API
where: crates/efr32mg2x-hal/src/acmp/mod.rs:143-310, crates/efr32mg2x-hal/src/board/mod.rs:853-858
severity: major
what: `Acmp0` offers `compare`, `output`, `is_ready`, `status`, `flags`, `enable/disable` and nothing that arms `IEN.RISE/FALL`, clears `IF`, or unmasks `ACMP0` in the NVIC, and no `service()` for a handler (the pattern `extint::service`, `Sysrtc::service_interrupts` and `i2c::on_interrupt` all follow). The only peripheral handle is private to `Acmp0`, and `Board` holds the PAC, so a caller cannot arm it either without `steal()`. Whether ACMP0 stays powered and clocked in EM2 (it needs `EM23GRPACLK`/no HF clock in its path) is not addressed anywhere.
why: "Wake on a comparator" is one of the five steps of the product path in the brief. As shipped, the product must poll `output()` in EM0, which defeats the battery budget, or name the PAC, which the crate's own rule calls a HAL that failed.
fix: Add `Acmp0::listen(Edge)`, `unlisten`, `fn on_interrupt() -> u32` (disarm-then-clear like I2C), and an `hal_acmp_wake` instrument that sleeps via `Board::sleep()` and records `em2entered=1` plus the wake edge, with a control where the threshold is never crossed and the board must time out on a SYSRTC alarm instead. Or list "ACMP interrupts / EM2 wake" as absent in the README.
confidence: high

## Two EM2 doors that disagree: Board::sleep() bypasses the EMU claim, and Emu::enter_em2 documents errors it never returns
where: crates/efr32mg2x-hal/src/board/mod.rs:879-881, crates/efr32mg2x-hal/src/sleep/mod.rs:43-58, crates/efr32mg2x-hal/src/emu/mod.rs:155-231, crates/efr32mg2x-hal/src/emu/mod.rs:1-22
severity: minor
what: `Board::sleep()` hands out a `Sleep` over `emu_ns` with no slot claim, while `Board::emu()` claims `Slot::Emu` and its `Emu::enter_em2` does the same `SLEEPDEEP`+`wfi` plus `EM23VSCALE`/`EM2DBGEN`. A product using both has two owners of `EMU.CTRL` (`Sleep::keep_debugger` and `enter_em2(config)` write the same `EM2DBGEN`). `enter_em2`'s doc says it returns `VoltageScaleFailed`/`Timeout`; the body always returns `Ok(())`. The module header lists "EM0 -> EM4", "EM4 IO Retention" and "Thread-Safe" as features and then, twelve lines later, says EM3 and EM4 are not offered; `CLAUDE.md` repeats "BOD, EM4 hibernate". Neither entry path does a `dsb` before `wfi`, which ARM recommends and emlib's `EMU_EnterEM2` does.
why: A reader of the rustdoc front matter is told EM4 exists; a product that chose `Sleep` for its simplicity loses the EM2 voltage-scale setting that `Emu` owns.
fix: Make `Sleep` a method of `Emu` (or have `Board::sleep` take `&Emu`), delete the false feature bullets and the impossible `# Errors`, add `cortex_m::asm::dsb()` before `wfi`.
confidence: high

## The rustdoc front page is stale and its Quick Start does not compile
where: crates/efr32mg2x-hal/src/lib.rs:17-63, crates/efr32mg2x-hal/src/lib.rs:67-85, crates/efr32mg2x-hal/src/clock/clocks.rs:131-134, crates/efr32mg2x-hal/src/clock/clocks.rs:217, crates/efr32mg2x-hal/src/delay/mod.rs:80-83
severity: major
what: `lib.rs`'s `//!` block -- appended to `crate-doc.md` and therefore the docs.rs landing page -- says SPI and USART are "Compiled, and waiting for a measured example" (both were measured on 2026-11-25 per HAL-MATURITY section 3), lists 15 of the 34 public modules (35 with `prelude`), and omits `board`, which is the only constructor path for most drivers. Its Quick Start writes `Clocks::new(dp.cmu_s, ClockConfig{..}).freeze()`, but `Clocks::new` returns `Result<(Clocks, CmuS), _>` and `freeze` takes a `CmuS` argument: it does not compile. The `Delay::new` doc example uses `dp.CMU_NS` (no such field) and `Default::default()` for a `ClockConfig`. These are `no_run` blocks in a target-only crate; the gate runs `cargo test --doc` on the host core crates, not on this one, so nothing compiles them. Even fixed, the example would hang (see the `Delay::new` finding).
why: The front page is what a `cargo add` user reads first; a non-compiling first example and a status block contradicting the crate's own README are the "0.1.0 announcing USART complete, I2C next" failure this project already published once.
fix: Replace the Quick Start with the `Board::take()` example from `README.md:257`, delete the hand-written status and module list from `lib.rs` (the generated README is the SSOT), and add `cargo test --doc -p efr32mg2x-hal --target thumbv8m.main-none-eabihf --no-run` (or `cargo rustdoc` with `--test-builder`) or mark target-only examples `ignore` with a reason.
confidence: high

## Two drivers for one SYSRTC, and the second one claims a clock this part refuses
where: crates/efr32mg2x-hal/src/rtc/mod.rs:1-20, crates/efr32mg2x-hal/src/rtc/mod.rs:81-110, crates/efr32mg2x-hal/src/sysrtc/mod.rs:165-260, crates/efr32mg2x-hal/src/lib.rs:79
severity: major
what: `rtc::Rtc::new(pac::Sysrtc0Ns)` is a second, older SYSRTC0 driver alongside `sysrtc::Sysrtc` (the one `Board` hands out, the BLE stack and Embassy use). It is not reachable from `Board`, no example or BSP uses it, and its header ticks "LFXO clock source" -- the oscillator `HANDOFF`/the parity audit record as refused on this part because its ready bit is absent. A non-Board user can build it from `pac::Peripherals` and reconfigure `CFG`/`CNT` underneath a running `Sysrtc` (the RAIL fault `bfar=0x500a_800c` recorded in `sysrtc.rs` is that class). The `rtc` directory also ships `pcf8563.rs`, an external I2C RTC chip driver, under a module documented as "SYSRTC0".
why: Two owners of the time base the radio depends on, one of them unmeasured and documenting a false capability: a consumer picking `rtc::Rtc` because its name is the obvious one gets the unproven path.
fix: Delete `rtc::Rtc` (or make it a thin alias over `sysrtc::Sysrtc`); move `Pcf8563` to `sensors`/a BSP; fix the LFXO line.
confidence: high

## The chip HAL is a board crate: XIAO-specific Board, sensors, display and buzzer, and no GPIO without Board
where: crates/efr32mg2x-hal/src/board/mod.rs:21, crates/efr32mg2x-hal/src/board/mod.rs:892-904, crates/efr32mg2x-hal/src/pin/mod.rs:153,238, crates/efr32mg2x-hal/src/sleep/mod.rs:32, crates/efr32mg2x-hal/src/sensors/mod.rs, crates/efr32mg2x-hal/src/display/ssd1306.rs, crates/efr32mg2x-hal/src/rtc/pcf8563.rs, crates/efr32mg2x-hal/src/microphone.rs:1-8
severity: major
what: The package is named `efr32mg2x-hal` (a family HAL, `mg24` a feature), but `Board` is documented as "Everything an application needs from the XIAO MG24 Sense + Expansion Base", `allocate_odd_cd_bus` and `converter()` hard-wire PC9, `microphone` is the Sense's MSM381 on PC8/PC9, and `sensors` (BME68x, LSM6DS3TR-C), `display` (SSD1306), `buzzer` and `rtc::pcf8563` are drivers for parts on Seeed's boards. Meanwhile the constructors for `Output`, `Input`, `EdgeWatch`, `Sleep`, `Letimer`, `Burtc`, `Prs`, `Pcnt`, `Gpcrc`, `Microphone`, `BitBangI2c` are `pub(crate)`: the only door to GPIO, sleep and the LE timers is `Board`. A user with any other MG24 board (or the vendor's own BRD2601) either pretends to be a XIAO or gets no GPIO.
why: crates.io names are permanent; publishing board and sensor drivers inside the chip HAL fixes the layering into the 0.x API, and a family HAL with no board-independent GPIO is not usable as one. The `xiao-mg24-bsp` crate already exists for exactly this content.
fix: For 0.1.0 at minimum: rename `Board` to something chip-level (`Peripherals`/`Hal`) that does clock gating and claims without board assumptions, move PC9/microphone/sensors/display/buzzer/pcf8563 to `xiao-mg24-bsp` (or an `external` crate), and make the pin constructors reachable from the chip-level owner. If that is too much, publish under a board name instead of the family name.
confidence: high

## Nine more "bounded" waits break and then do the write the crate has measured to fault
where: crates/efr32mg2x-hal/src/timer/mod.rs:126-131, crates/efr32mg2x-hal/src/pwm/mod.rs:106-110, crates/efr32mg2x-hal/src/board/mod.rs:1168-1172, crates/efr32mg2x-hal/src/board/mod.rs:1269-1273, crates/efr32mg2x-hal/src/pcnt/mod.rs:182-193, crates/efr32mg2x-hal/src/pcnt/mod.rs:264-271, crates/efr32mg2x-hal/src/eusart/mod.rs:132-141, crates/efr32mg2x-hal/src/eusart/mod.rs:158-172, crates/efr32mg2x-hal/src/eusart/mod.rs:190-201, crates/efr32mg2x-hal/src/i2c/mod.rs:257-266
severity: major
what: Each of these waits for `EN.DISABLING`, `SYNCBUSY` or `STATE.BUSY` with a counter and, on exhaustion, `break`s and continues -- returning `()` from a function that has no way to report. What follows is in every case the access the crate's own comments record as fatal when done early: `CFG`/`TOP` with TIMER still disabling (`BFAR = 0x4004_801C`, HAL-MATURITY 5b), `CFG0` with EUSART still enabled (`BFAR=0x4b010008`, `eusart/mod.rs:150`), PCNT `CMD` inside a synchroniser period ("it halts the core", `pcnt.rs:262`). So the bound does not turn a hang into an error, it turns a hang into a precise bus fault or a silently dropped write. The crate already has the right shape in the same tree: `acmp` returns `NeverDisabled/NeverReset/NeverReady`, `mvp` returns `StuckDisabling`, `usart`/`eusart` TX return `Timeout`, `aes` returns `NeverDone{status, polls}`. These are the stragglers, together with the SYSRTC and board HFRCOEM23 ones written up separately.
why: Sub-question 1(b)/(c) exactly, and the class the project paid for twice (F20, PCNT `CMD`). A product sees a hard fault with a `BFAR` in a peripheral it configured correctly, on a marginal clock, at a customer.
fix: One helper, `fn bounded(mut cond: impl FnMut() -> bool, limit: u32) -> Result<(), Stuck>`, used everywhere; every `break` site becomes `?`, and the functions above (`set_internal_loopback`, `wait_divider`, `wait_enables`, `Pcnt::sync`/`wait_disabled`, the TIMER/PWM disable) return `Result`. A gate check: `grep -n 'break;' ` within three lines of a spin counter in `src/` (outside `cores/`) must be empty. `I2c::abort` is recovery and may stay best-effort, but should return whether the bus went idle.
confidence: high

## The `mg24` feature cannot be turned off, and the manifest says the opposite
where: crates/efr32mg2x-hal/Cargo.toml:21, crates/efr32mg2x-hal/Cargo.toml:37-40, crates/efr32mg2x-pac/Cargo.toml ([features] default = ["mg24", "critical-section"])
severity: minor
what: The HAL depends on `efr32mg2x-pac` without `default-features = false`, and the PAC's defaults are `["mg24", "critical-section"]`. So `efr32mg2x-hal = { default-features = false }` still compiles the MG24 register map: the HAL's `mg24` feature is a no-op, and its comment ("Turning it off without naming another one fails to compile inside the PAC") is false. When a second part is added as a PAC feature, a consumer selecting it will get both devices' features at once.
why: Feature semantics are part of the published API and cannot be fixed without a breaking release once a second device exists. Cheap now, expensive later.
fix: `efr32mg2x-pac = { path = "../efr32mg2x-pac", version = "0.1.1", default-features = false, features = ["critical-section"] }`; `mg24 = ["efr32mg2x-pac/mg24"]` then means what it says. Add a gate line: `cargo check -p efr32mg2x-hal --no-default-features --target thumbv8m.main-none-eabihf` must FAIL.
confidence: high

## The linker layout is imposed by the PAC, and the HAL ships a second copy of device.x
where: crates/efr32mg2x-pac/build.rs:7-27, crates/efr32mg2x-pac/memory.x, crates/efr32mg2x-hal/build.rs:13-25, crates/efr32mg2x-hal/device.x
severity: minor
what: The HAL's build script explains why it stopped emitting `memory.x` (two layouts in the search path, first match wins, NVM3 reservation silently ignored). The same race is still there for every consumer: the PAC puts its `memory.x` on the link search path, and a product that needs a different one -- the Gecko bootloader, which this repository carries in `crates/efr32mg24-bootloader`, puts the application at an offset -- writes its own `memory.x` the cortex-m-rt way and gets whichever directory the linker searches first. The HAL also copies its own `device.x` beside the PAC's; they are identical today and nothing keeps them so.
why: cortex-m-rt's convention is that `memory.x` belongs to the application; a PAC that provides one makes an OTA-capable product's layout depend on `-L` ordering. The PAC is already published, so this is a 0.1.2 PAC change, but the HAL's 0.1.0 inherits it.
fix: Put the PAC's `memory.x` behind an opt-in feature (`memory-x`, the convention in stm32/nrf/rp PACs); drop the HAL's `device.x` and its build-script copy (the PAC's `rt` already provides it).
confidence: medium (the race is the one the HAL's own comment measured; whether a given product hits it depends on its build script)

## The README's "proven" and "absent" tables miss what a product reader most needs to know
where: crates/efr32mg2x-hal/README.md:172, crates/efr32mg2x-hal/README.md:180-182, crates/efr32mg2x-hal/README.md:205-213, crates/efr32mg2x-hal/README.md:215-225
severity: major
what: The README is honest about slave modes and families it does not touch, and that is the right model. But (1) the `CMU/EMU` row lists `LFXO` under "Driven, and proven on the part", while `clock/clocks.rs` refuses to select it (readiness bit absent, `HANDOFF` 2026-11-28 item 3) and `rtc/mod.rs` advertises it. (2) "Absent: modes" omits: LDMA-fed IADC streaming (the microphone polls), DMA channels 1-7 (`Dma` exposes `channel0` only), interrupt-driven/async DMA (stage 4), ACMP interrupts and EM2 wake, EM3/EM4 entry (the EMU module says "not offered"), USART/EUSART receive timeouts and auto-baud, LFXO, the `embassy` integration living outside this crate, and that async I2C needs a busy-polling executor. (3) Line 213 links the radio to `https://crates.io/crates/efr32mg24-radio`; no crate of that name exists in this workspace (the radio crates are `efr32mg24-rail-sys`/`efr32mg24-bluetooth-sys`, unpublished by policy), so the link is dead today and points at a name anyone can register tomorrow. (4) The `EMU` row's proof `hal_em2_sleep` is the only EM2 evidence, and it does not exercise `Emu::enter_em2` vs `Sleep::enter` both.
why: Sub-question 7: "a 0.1.0 that says what it does not do is publishable; one that is silently partial is not." Each omission above is a capability a battery BLE sensor product would assume from the crate name and the CLAUDE.md summary.
fix: Move LFXO to "absent (refused: no readiness bit)"; add the eight rows above to "Absent: modes"; replace the crates.io link by the repository path of the radio crates and the statement that they are not published; make `scripts/check-publishable.py` refuse any `crates.io/crates/<name>` link whose name is not in the registry index or the workspace.
confidence: high

## Board swallows the Cortex-M core peripherals and gives none back; with RTIC it also burns the PAC singleton
where: crates/efr32mg2x-hal/src/board/mod.rs:22-27, crates/efr32mg2x-hal/src/board/mod.rs:54-69
severity: major
what: `Board::take` takes `pac::Peripherals` first, then `cortex_m::Peripherals::take()?`, and stores the latter in a private `_cp` with no accessor. Consequences: (1) an application cannot set interrupt priorities (`NVIC::set_priority` needs `&mut NVIC`), configure `SCB` (vector table offset for a bootloader, fault handlers, `SLEEPONEXIT`), the MPU, or `DCB/DWT` without `steal()` -- which the crate's own `sleep.rs`, `pwm.rs` and `dwt.rs` then do internally. (2) Under RTIC, which takes the core peripherals itself before `init`, the second `take()` fails and `Board::take` returns `None` -- after `pac::Peripherals::take()` already succeeded, so the PAC singleton is consumed and dropped and can never be taken again.
why: Interrupt priorities are not optional in a product with a BLE stack (RAIL requires its radio IRQs at the highest priority and the application's below it); every async driver here (I2C, extint, DMA irq, SYSRTC) shares the priority space with the radio. The two mainstream frameworks either cannot be combined with `Board` (RTIC) or must reach behind it.
fix: Take `cortex_m::Peripherals` *as an argument* (`Board::new(cp: cortex_m::Peripherals)` or `Board::take_with(cp)`), or take it first and only then the PAC; expose `fn nvic(&mut self) -> &mut NVIC` / `fn scb(&mut self) -> &mut SCB`, or return the unused core peripherals from `take()`.
confidence: high

## SAFETY notes are present everywhere, and several of them are false
where: crates/efr32mg2x-hal/src/cores/dma.rs:47-49, crates/efr32mg2x-hal/src/sysrtc/mod.rs:168-170, crates/efr32mg2x-hal/src/sysrtc/mod.rs:239, crates/efr32mg2x-hal/src/board/mod.rs:1500-1504, crates/efr32mg2x-hal/src/microphone.rs:37
severity: major
what: `scripts/check-safety-notes.py` proves a note exists next to each `unsafe`; it cannot prove the note is true, and these are not: (1) `Transfer::new` -- "`Drop` stops the channel before the borrow ends" (not under `mem::forget`). (2) `unsafe impl Send for Sysrtc` -- "a second value is prevented by `Board::sysrtc` being reachable only from the singleton `Board`", but `Sysrtc::take(&CmuNs, &Sysrtc0Ns)` and `Sysrtc::ensure_running(&CmuBlock)` are `pub` and callable any number of times by anyone holding the PAC. (3) `Board::converter` -- the `'static` IADC view is justified by "the same argument `gpio_static` makes", then wrapped in a `Copy` type, so the claim the board just made is undone. The HAL-MATURITY "safety: B" grade rests on note coverage, which is the instrument-that-cannot-fail pattern the project rules name.
why: An unsound `unsafe` with a confident comment is worse than one without: reviewers stop at the comment.
fix: Fix the three invariants (findings above); make `Sysrtc::take`/`ensure_running` `pub(crate)` (the BLE stack path can go through `Board::prepare_sysrtc_clocks`, which already exists); add to the safety check a list of "invariant must name its enforcer" -- a note that says "only reachable from X" must be next to an item that is in fact not `pub`.
confidence: high

## HAL-MATURITY 2026-11-25: what is closed and what is not
where: docs/04-reference/HAL-MATURITY-2026-11-25.md sections 3-6
severity: note
what: Closed, by the tree: section 5 items 1 (`missing_docs` exemptions -- `cores` is private and documented), 2 (`cores::i2c::sim` no longer public), 3 (SAFETY notes on every site, gate-enforced), 4 (prose `docs/` links now repository URLs), 5 (CHANGELOG/CLAUDE.md now say the HAL is withdrawn), 6 (`dwt::start` returns `NotRunning`), 7 (SPI and USART measured). Not closed: (a) API hygiene's "remaining gap ... peripherals owned by the board and moved into drivers" -- still a run-time table, now also defeated by a `Copy` converter, unclaimed pins, an unreachable `Dma` and a `pub Sysrtc::take`; (b) the evidence row for `dma` cites "LDMA streams the microphone", which the microphone driver itself denies; (c) error handling's "the same distinction [timeout vs lock] has not been swept across the rest of the crate" -- confirmed open: the silent-`break` waits above; (d) the `delay` evidence it relies on predates the 2026-11-28 rewrite. Its grades for documentation and layering stand.
why: The previous assessment is cited as the pre-publication bar; four of its premises have moved.
fix: Append an update section with the four items, as was done on 2026-11-27 for documentation.
confidence: high

## Panics and todo!: the brief's counts are not defects
where: crates/efr32mg2x-hal/src/clock/frozen.rs:63, crates/efr32mg2x-hal/src/route/mod.rs:102, crates/efr32mg2x-hal/src/cores/*.rs (`#[cfg(test)]` modules), crates/efr32mg2x-hal/src/pin/mod.rs:47-76
severity: note
what: The single `unimplemented!` is in a hidden doc-test line (`/// # let clocks: FrozenClocks = unimplemented!();`), not code. Every `.unwrap()`/`.expect()` found by `grep` in `src/` is inside a `#[cfg(test)]` module (`route.rs:102`, `cores/{spi,adc,i2c,usart}.rs`) or a doc comment; none is on a production path. The panics that *are* reachable from public API are the deliberate `assert!`s in `pin::set_mode`/`mode_shift` (pin >= 16, port B/D pin >= 8) and the `1 << channel` shifts in `dma::{trigger,channel_busy,channel_enabled}`; none of `Board::output_on`/`input_on`/`i2c_on`/`dma::trigger` has a `# Panics` section.
why: Only the last sentence needs work.
fix: Add `# Panics` sections; range-check the DMA channel arguments.
confidence: high

## wrong premises

1. **"Every blocking operation in this crate is a poll with a bound."** No. `Delay::delay_ms` (`while !has_wrapped() {}`) and `spin_ticks` have no bound at all, and since 2026-11-28 the first one is a hang for any `Delay::new` user. Async I2C has no bound either: its doc says it counts wake-ups, the struct does not. And a large share of the waits that *do* have a bound throw the result away (`break`) and do the access the crate has measured to fault. The right question is not "is there a bound" but "what does the code do when the bound is reached"; a quarter of the sites answer "proceed".

2. **"Run an IADC microphone over LDMA."** The microphone driver says in its header that it does not use LDMA ("The DMA path belongs later"), and `Dma` cannot be obtained in a `Board` program anyway. The brief inherited this from `CLAUDE.md` and the maturity record. Sub-question 5 assumed a path that does not exist.

3. **"The HAL hands out what it owns, so no example names `pac::`" as a sufficient ownership rule.** It produced the opposite of a family HAL: every constructor became `pub(crate)` behind a `Board` that is the XIAO MG24 Sense, with its pins and sensors. The rule measures *examples*; the cost lands on every consumer who does not have that board. A HAL's ownership model is moving singletons into drivers (or a chip-level `split()`), not a board facade with a run-time table -- and the table is already bypassed by a `Copy` derive, by unclaimed pins, by `pub Sysrtc::take`, and by `i2c_static`.

4. **"313 unsafe sites, each with a SAFETY note" as evidence of soundness.** The gate proves the note is present. The two soundness holes that matter most -- the `mem::forget` DMA guard and the `Send`/singleton claim for `Sysrtc` -- both have notes, and the notes are wrong. A presence check on safety comments is the "instrument that cannot fail" the project rules forbid.

5. **"Publishing 0.1.0 means a minimal working version, not a stable API."** True for API shape: `0.x` allows `0.2` to break everything, so the scope, pin-ownership and `Board`/RTIC findings are majors, not blockers. Not true for soundness: a safe function that lets a caller corrupt memory gets a RUSTSEC advisory against *that* version for ever, and docs.rs keeps the non-compiling, hanging Quick Start of 0.1.0 online after 0.1.1 ships. A crate name is also permanent: publishing board and sensor drivers under `efr32mg2x-hal` fixes the family name to one board's content. The blockers in this file are exactly the things a later version cannot take back.

6. **"Judge whether the known open items should block."** None of them should: LFXO refusal, no USART timeout/auto-baud, master-only I2C/SPI, no DMA stage 4 are all fine for 0.1.0 *if the README says so* (most of them it does not yet -- see the README finding), and `apps/dosimeter-ble`'s warnings are not in the package at all. The things that should block were not on the list: they were introduced or left behind by the last two days of changes (`delay` option B, SYSRTC `IEN` store, async I2C waker) and by an instrument record that predates the code it certifies.

7. **"58 unwrap/expect and 1 todo!/unimplemented! in src/."** All of them are in `#[cfg(test)]` modules or doc comments; the `unimplemented!` is a hidden doc-test line. There is no panic-from-`unwrap` defect to find; the reachable panics are deliberate `assert!`s that lack `# Panics` docs.

8. **"`DOUT` has no atomic set/clear register on this part"** (a premise in `pin.rs:170-180`, which the brief's sub-question 3 would inherit). On Series 2 every peripheral, GPIO included, has the `_SET`/`_CLR`/`_TGL` alias windows at `+0x1000/+0x2000/+0x3000` -- emlib's `GPIO_PinOutSet` on Series 2 is `GPIO->P_SET[port].DOUT = 1 << pin` -- and this crate already uses the `_CLR` window in `alias.rs` for `IF`. The SVD not naming `DOUTSET` is not the part lacking it. Medium confidence; one write to `GPIO_S_BASE + 0x1000 + DOUT offset` with an LED on the pin settles it. If true, the `DOUT` critical sections can go and the RMW races in `set_mode` are the only ones left.

9. **"EM3" as a separate mode a HAL "enters".** On Series 2, EM2 and EM3 are the same `SLEEPDEEP` + `wfi`; which one results is decided by which oscillators are still requested (an LF clock in use keeps it EM2). A HAL that "offers EM3" is really offering "release every LF clock requester first", which is an ownership question across `sysrtc`, `letimer`, `burtc` and `acmp` -- not a missing method in `emu`.

10. **Sub-question 6's "is `publish = false` going to embarrass a consumer".** It cannot reach one: it blocks the upload, and lifting it is by project rule the act of publishing. What does reach a consumer is the no-op `mg24` feature and the PAC-imposed `memory.x`.
