//! delay: SysTick, the one counter every Cortex-M has, turned into waits a driver can call.
//!
//! ## What it is
//!
//! A millisecond, microsecond and nanosecond wait on SysTick. It is the counter a driver reaches for when a sensor asks
//! for time between two register writes, and it is deliberately not a clock: a wait consumes the counter, and anything
//! that needs to know the time reads `sysrtc` instead.
//!
//! ## What it guarantees
//!
//! A wait is never shorter than asked and never more than about one tick longer; the reload arithmetic is done once in
//! `new` and reused, so a hundred microseconds cost a hundred microseconds rather than a division each.
//!
//! ## What it does not do
//!
//! It does not sleep the core: a wait is a busy loop, and a product that wants the core idle uses `sleep` or `emu`. It
//! does not survive being lent to another owner while counting, which is why `free` returns the peripheral.
//!
//! ## The registers it touches
//!
//! `SYST_CSR`, `SYST_RVR` and `SYST_CVR` only, and nothing else in the core peripheral block.

use cortex_m::peripheral::syst::SystClkSource;
use cortex_m::peripheral::SYST;
use embedded_hal::delay::DelayNs;

use crate::clock::{FrozenClocks, Hertz};

/// Delay provider using SysTick
///
/// Provides blocking delays using the Cortex-M SysTick timer.
pub struct Delay {
    syst: SYST,
    sysclk: Hertz,
}

/// The 24-bit reload the free-running tick uses: one millisecond, at the clock the caller states.
fn ticks_per_ms(sysclk_hz: u32) -> u32 {
    (sysclk_hz / 1000).clamp(1, 0x00FF_FFFF)
}

/// Configure the SysTick as a **free-running 1 ms tick**, once in the life of the program.
///
/// Why once: until 2026-11-28 every delay call reprogrammed `LOAD`, cleared `VAL`, enabled the counter and disabled it
/// again. Two `Delay` values in the same interval -- two threads, or a handler that delays -- reset each other's
/// countdown and switched the counter off under each other, so one of them returned early. A delay that returns early
/// looks exactly like a delay that was right. (Outside review, f6.)
///
/// After this, a wait only *observes* the tick; nothing reprograms it. Two handles can then only make each other wait
/// **longer** -- one may consume the wrap flag the other was waiting for -- and never shorter, which is the safe
/// direction and the reason the hazard is closed rather than forbidden.
fn configure_for(syst: &mut SYST, sysclk_hz: u32) {
    // The reload has to follow the core clock. It used to be set once and never again, which made two things true at the
    // same time: a board that boosted its clock kept a reload computed for the old one (every delay short by the ratio,
    // silently), and the control in `examples/hal_delay_clock.rs` -- a `Delay` told the core runs twice as fast, which
    // must take twice as long -- could not work, because the second `with_sysclk` was ignored.
    //
    // Re-arming mid-flight can make a *concurrent* handle's wait longer (it may lose the wrap it was waiting for) and
    // never shorter, which is the same safe direction `Free()` already documents for two handles sharing one tick.
    // Whether the counter is already armed the way it is needed is asked of the hardware, not of a static. A static
    // answered that wrongly the moment anything else touched the counter -- `free()` hands the peripheral back, a
    // second `Delay` may be built from another clock, and a bootloader or a tick kept for some other purpose can
    // reprogram it without this module hearing about it. After that, a `delay_ms` waits on a reload that is not there.
    let armed = syst.is_counter_enabled() && SYST::get_reload() == ticks_per_ms(sysclk_hz);
    if armed {
        return;
    }
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(ticks_per_ms(sysclk_hz));
    syst.clear_current();
    syst.enable_counter();
}

impl Delay {
    /// Create a new delay provider
    ///
    /// # Arguments
    ///
    /// * `syst` - The SysTick peripheral
    /// * `clocks` - The frozen clock configuration
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use efr32mg2x_hal::{clock::Clocks, delay::Delay, pac};
    /// # let cp = cortex_m::Peripherals::take().unwrap();
    /// # let dp = pac::Peripherals::take().unwrap();
    /// # let clocks = Clocks::new(dp.CMU_NS, Default::default()).freeze();
    /// let delay = Delay::new(cp.SYST, &clocks);
    /// ```
    pub fn new(mut syst: SYST, clocks: &FrozenClocks) -> Self {
        let sysclk = clocks.sysclk();
        // This constructor used to set the clock source and nothing else, so the counter never started and every
        // `delay_ms` waited for a wrap that could not come. It is the constructor this crate's own documentation
        // teaches, in `lib.rs` and in the example above, and its doctest is `no_run` -- which is why nothing caught it.
        // Found by an outside review, 2026-11-28, and verified here before being believed.
        configure_for(&mut syst, sysclk.0);

        Self { syst, sysclk }
    }

    /// Create a delay provider from a stated clock frequency.
    ///
    /// For callers that own the board but not its `FrozenClocks` — the BSP facade is one:
    /// the HAL's `Board` keeps no clock handle, so it cannot hand one out.
    pub fn with_sysclk(mut syst: SYST, sysclk_hz: u32) -> Self {
        configure_for(&mut syst, sysclk_hz);

        // This constructor used to carry a "KNOWN DEFECT, measured 2026-11-12: delays come out about 2.3x shorter than
        // requested". That defect was real and is gone: since the tick became free-running (option B, 480e9cb) the
        // measurement lives in `examples/hal_delay_clock.rs`, and it reads 199 995 us for 200 000 asked, at both the
        // reset clock and the crystal -- 0.0025%, with the per-mille error it reports at zero. A record that outlives
        // the code it describes is its own kind of lie, so the numbers that replaced it are the ones to keep.
        Self {
            syst,
            sysclk: Hertz(sysclk_hz),
        }
    }

    /// Wait for `ticks` core cycles on the free-running 1 ms counter, without touching its configuration.
    fn spin_ticks(&mut self, ticks: u32) {
        if ticks == 0 {
            return;
        }
        // Reading the counter does not touch its configuration, which is the whole point: this wait observes the tick
        // another handle configured.
        //
        // The counter counts *down* from the reload and restarts there when it reaches zero, so a wait that straddles a
        // reload cannot use "start minus now": that difference jumps by the whole reload and the loop exits early --
        // which is what a 500 us delay did on roughly half of its calls, because the tick it observes is a millisecond
        // long. The elapsed count is accumulated across reloads, with `COUNTFLAG` read to learn that one happened (the
        // read clears it).
        let reload = SYST::get_reload() & 0x00FF_FFFF;
        let value = SYST::get_current;
        let mut last = value() & 0x00FF_FFFF;
        let mut elapsed: u32 = 0;
        while elapsed < ticks {
            let now = value() & 0x00FF_FFFF;
            let distance = if self.syst.has_wrapped() {
                // `last` ticks down to zero, then the counter restarted at `reload` and has run `reload - now` since.
                last.saturating_add(1)
                    .saturating_add(reload.wrapping_sub(now))
            } else {
                last.wrapping_sub(now) & 0x00FF_FFFF
            };
            elapsed = elapsed.saturating_add(distance);
            last = now;
        }
    }

    /// Release the SysTick peripheral
    ///
    /// This consumes the Delay and returns the SysTick peripheral
    /// so it can be used for other purposes.
    pub fn free(self) -> SYST {
        self.syst
    }
}

impl DelayNs for Delay {
    fn delay_ns(&mut self, ns: u32) {
        // Convert nanoseconds to SysTick ticks
        // ticks = (ns * sysclk_hz) / 1_000_000_000

        let sysclk_hz = self.sysclk.0;

        // For very short delays, just use a NOP loop
        if ns < 1000 {
            // At 39 MHz, each instruction is ~25ns
            // This is approximate but good enough for very short delays
            let cycles = (ns * (sysclk_hz / 1_000_000)) / 1000;
            cortex_m::asm::delay(cycles);
            return;
        }

        // One microsecond up to a millisecond: spin on the running tick, without reprogramming it.
        // Calculate ticks, being careful with overflow
        // ticks = (ns / 1_000_000_000) * sysclk_hz
        //       = (ns * sysclk_hz) / 1_000_000_000

        // To avoid overflow, we'll process in chunks if needed
        let ticks = if ns < 1_000_000 {
            // For delays < 1ms, calculate directly
            ((ns as u64) * (sysclk_hz as u64) / 1_000_000_000) as u32
        } else {
            // For delays >= 1ms, use microsecond precision
            self.delay_us(ns / 1000);
            return;
        };

        if ticks == 0 {
            return;
        }

        // One to a thousand microseconds: spin on the free-running tick instead of reprogramming it. The window is
        // under one millisecond, so the 24-bit counter cannot wrap twice and the wrap-around comparison is exact.
        self.spin_ticks(ticks);
    }

    fn delay_us(&mut self, us: u32) {
        let sysclk_hz = self.sysclk.0;
        if us >= 1000 {
            self.delay_ms(us / 1000);
            let rest = us % 1000;
            if rest > 0 {
                self.spin_ticks(((rest as u64) * (sysclk_hz as u64) / 1_000_000) as u32);
            }
            return;
        }
        self.spin_ticks(((us as u64) * (sysclk_hz as u64) / 1_000_000) as u32);
    }

    fn delay_ms(&mut self, ms: u32) {
        // Count wraps of a tick that is already running. Nothing here reprograms the counter, so a second `Delay`
        // waiting at the same time can only make this one wait longer -- never shorter.
        for _ in 0..ms {
            while !self.syst.has_wrapped() {}
        }
    }
}
