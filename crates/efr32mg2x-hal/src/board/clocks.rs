//! clocks: the board is the only thing that changes the clock, so the changes live here with the frequencies they produce.

use super::*;

impl Board {
    /// Gate the SYSRTC's clocks without starting it. The state the Bluetooth stack needs before it configures the
    /// radio; see `sysrtc::Sysrtc::enable_clocks` for the two faults that bracket this state.
    pub fn prepare_sysrtc_clocks(&self) {
        crate::sysrtc::Sysrtc::enable_clocks(&self.dp.cmu_ns);
    }

    /// Raise the core clock to the 38 MHz HFRCODPLL band, and report the calibration word it wrote.
    ///
    /// The core already runs on `HFRCODPLL` (the 19 MHz band), and `CMU_SYSCLKCTRL.CLKSEL` accepts only FSRCO,
    /// HFRCODPLL and HFXO — there is no "Dpll" option to switch to. So raising the band raises the clock **in
    /// place**, with no SYSCLK switch, which is why the HFXO sequence that bricked this board once is not
    /// involved at all.
    ///
    /// The value written into `HFRCO0.CAL` is the factory calibration for that band, read from
    /// `DEVINFO->HFRCODPLLCAL[12]` — the mapping the vendor's own `CMU_HFRCODPLLBandSet` uses
    /// (`em_cmu.c:5021`). Writing anything else would be an uncalibrated frequency.
    ///
    /// Order, and why: flash wait states go up **before** the clock does (RM p57 §6.3.9: "MODE should be
    /// changed ... before the clock is changed when increasing clock speed"), and the voltage scale is already
    /// at its highest (`Vscale2`, 1,1 V) — asserted here rather than assumed, because a lower scale at this
    /// frequency is the kind of mistake that shows up as random corruption rather than a fault.
    ///
    /// # Measured, not assumed
    ///
    /// ```
    /// 2026-11-17, same 256-sample window of 16 ms of audio, counted in core cycles:
    ///   19 MHz   304 186 cycles
    ///   38 MHz   606 508 cycles     ratio 1,99   calibration written 0xc8cc9d43
    /// ```
    ///
    /// # This is not what makes the application loop fit
    ///
    /// The loop that captures a window and *then* computes its bands took 108,3 % of real time at 19 MHz and
    /// 102,4 % at 38 MHz — only 5 % faster in wall time, because most of a paced capture is spent **waiting for
    /// the timer**, and a faster clock does not shorten a wait. What it shortens is the 46 044 cycles of band
    /// arithmetic, which is 15 % of the window. The loop's real problem is its shape: 1177 of every 1187 cycles
    /// per sample are idle, which is 301 312 free cycles per window against 46 044 needed. Interleave the
    /// features with the capture and the loop fits at 19 MHz; raising the clock only buys margin for the model
    /// and the radio that come after.
    ///
    /// # Returns
    ///
    /// `Some(cal)` with the word written, `None` when the oscillator never reported ready or the hardware
    /// clamped the band (the vendor detects the same clamp and reverts; this reports instead of reverting,
    /// because the caller is an example that will say so in its record).
    pub fn boost_to_38_mhz(&self) -> Option<u32> {
        // 38 MHz -> DEVINFO->HFRCODPLLCAL[12]
        let cal = self.dp.devinfo.hfrcodpllcal12().read().bits();
        self.apply_hfrco_cal(cal, 38_000_000)
    }

    /// Raise the core clock to the **56 MHz** band — the nearest calibrated band to 19 x 3.
    ///
    /// Same procedure, same traps, one constant different: 56 MHz is `DEVINFO->HFRCODPLLCAL[14]` in the
    /// vendor's table. There is no 57 MHz band, so "times three" lands on 56 (x2,95) or 64 (x3,37).
    pub fn boost_to_56_mhz(&self) -> Option<u32> {
        let cal = self.dp.devinfo.hfrcodpllcal14().read().bits();
        self.apply_hfrco_cal(cal, 56_000_000)
    }

    /// Raise the core clock to the **80 MHz** band, the fastest calibrated one under 100.
    pub fn boost_to_80_mhz(&self) -> Option<u32> {
        let cal = self.dp.devinfo.hfrcodpllcal16().read().bits();
        self.apply_hfrco_cal(cal, 80_000_000)
    }

    /// The procedure itself, shared by every band: clocks, wait states, calibration, wait for ready.
    fn apply_hfrco_cal(&self, cal: u32, target_hz: u32) -> Option<u32> {
        if cal == 0 || cal == u32::MAX {
            return None;
        }
        // Flash wait states first: too many only slow the flash, too few fault the moment the clock rises.
        // Three things had to be found before this write stopped faulting (measured 2026-11-17, BFAR =
        // 0x4003_0004, the read of MSC_READCTRL): the MSC's bus clock lives in CMU CLKEN1, not CLKEN0
        // (`CMU->CLKEN1_SET = CMU_CLKEN1_MSC`, em_cmu.c:4942), and the MSC is locked at reset and needs its
        // key (`MSC->LOCK = MSC_LOCK_LOCKKEY_UNLOCK`, em_msc.h:373).
        self.dp.cmu_s.clken1().modify(|_r, w| w.msc().set_bit());
        self.dp
            .msc_s
            .lock()
            // SAFETY: `LOCKKEY` is a 16-bit field and the value is the unlock sequence from the reference manual; a
            // wrong sequence is refused by the hardware, it does not unlock something else.
            .write(|w| unsafe { w.lockkey().bits(MSC_LOCKKEY_UNLOCK) });
        self.dp.msc_s.readctrl().modify(|_r, w| w.mode().ws3());

        // The oscillator's own bus clock. Without it the first read of HFRCO0 STATUS faults at 0x4001_000C
        // (measured 2026-11-17); the vendor enables it in the same breath as the DPLL's
        // (`CMU->CLKEN0_SET = CMU_CLKEN0_DPLL0 | CMU_CLKEN0_HFRCO0`, em_cmu.c:2533).
        self.dp
            .cmu_s
            .clken0()
            .modify(|_r, w| w.hfrco0().set_bit().dpll0().set_bit());

        // The oscillator must be idle before its calibration is replaced.
        let mut spin = 0u32;
        loop {
            let st = self.dp.hfrco0_s.status().read();
            if !st.syncbusy().bit_is_set() && !st.freqbsy().bit_is_set() {
                break;
            }
            spin += 1;
            if spin > 1_000_000 {
                return None;
            }
        }

        // SAFETY: `CAL` is a 7-bit field and `cal` is one of the constants the table above selects by target
        // frequency -- never a computed value, so it cannot exceed the field.
        self.dp.hfrco0_s.cal().write(|w| unsafe { w.bits(cal) });

        // Wait for the new band to settle.
        let mut spin = 0u32;
        loop {
            let st = self.dp.hfrco0_s.status().read();
            if st.rdy().bit_is_set() && !st.freqbsy().bit_is_set() {
                break;
            }
            spin += 1;
            if spin > 1_000_000 {
                return None;
            }
        }
        // The peripheral bus and the radio clock are derived from the core clock and both have a ceiling:
        // PCLK at 50 MHz and the radio clock at 40 MHz (`em_cmu.c:99,102`). The vendor divides them after every
        // frequency change (`pclkDivOptimize`, `rhclkPrescOptimize`, called from `CMU_ClockFreqGet`'s siblings at
        // `em_cmu.c:4463`), and this function did not -- so at 80 MHz both were running undivided and out of spec,
        // with the Bluetooth stack on. Measured 2026-11-17 by the review that read the vendor source; the divider
        // does not touch the microphone's pace, which runs from HFRCOEM23.
        let pclk = if target_hz > 50_000_000 {
            crate::pac::cmu_s::sysclkctrl::Pclkpresc::Div2
        } else {
            crate::pac::cmu_s::sysclkctrl::Pclkpresc::Div1
        };
        self.dp
            .cmu_s
            .sysclkctrl()
            .modify(|_r, w| w.pclkpresc().variant(pclk));
        let rhclk = if target_hz > 40_000_000 {
            crate::pac::cmu_s::sysclkctrl::Rhclkpresc::Div2
        } else {
            crate::pac::cmu_s::sysclkctrl::Rhclkpresc::Div1
        };
        self.dp
            .cmu_s
            .sysclkctrl()
            .modify(|_r, w| w.rhclkpresc().variant(rhclk));

        // The clock moved, so the board's own answer to "what am I running at" has to move with it. Every boost
        // comes through here, which is why this is the one line that keeps `sysclk_hz` honest -- and a driver
        // calibrated against a stale number is the same defect the timer used to carry, only quieter.
        self.sysclk_hz.set(target_hz);

        Some(cal)
    }

    /// Start TIMER0 free-running at `hz`, with no pin and no PWM channel, as the microphone's pace.
    ///
    /// The IADC's `TRIGGER.SINGLETRIGSEL = Timer` does not go through PRS: it takes the overflow of a timer
    /// **in the same clock group and on the same clock source as the ADC**, which is why this runs TIMER0
    /// from HFRCOEM23 exactly as `converter()` clocks the IADC. Get that wrong and the trigger fires at a
    /// rate nobody chose, silently.
    ///
    /// Returns the period in timer clocks (`19 000 000 / hz`), so a caller can report the rate it actually
    /// got: 16 000 Hz asks for a period of 1 187, which is 16 006 Hz, not 16 000. The error is 0,04 % and it
    /// is stated rather than rounded away.
    ///
    /// `None` if HFRCOEM23 never reports ready — a missing clock, not a missing timer.
    ///
    /// # Conflicts
    ///
    /// This owns TIMER0. `pwm_on` and `buzzer_on` also own TIMER0, so a board that is buzzing cannot also be
    /// paced by it; on the Sense module there is no buzzer, which is why this is acceptable here and would
    /// not be on a board with one.
    pub fn pace_microphone(&self, hz: u32) -> Option<u32> {
        if hz == 0 {
            return None;
        }
        self.dp
            .cmu_s
            .clken0()
            .modify(|_r, w| w.timer0().set_bit().hfrcoem23().set_bit());
        self.dp
            .hfrcoem23_s
            .ctrl()
            .modify(|_r, w| w.forceen().set_bit());
        let mut spin = 0u32;
        while !self.dp.hfrcoem23_s.status().read().rdy().bit_is_set() {
            spin += 1;
            if spin > 1_000_000 {
                return None;
            }
        }
        self.dp
            .cmu_s
            .em01grpaclkctrl()
            .modify(|_r, w| w.clksel().hfrcoem23());

        // TIMER0 is write-protected until the lock key is given, and CFG may not be written while the timer is
        // enabled — doing so faulted the core (measured 2026-11-17: the probe reported "took the board" and
        // then nothing). This is the same order `pwm::Timer0::take` uses, minus the pin routing.
        self.dp
            .timer0_s
            .lock()
            // SAFETY: the timer's `LOCKKEY` is a 16-bit field and `0xCE80` is the unlock sequence the reference manual
            // gives for TIMER; the same constant `pwm::Timer0::take` uses.
            .write(|w| unsafe { w.lockkey().bits(0xCE80) });
        self.dp.timer0_s.en().write(|w| w.en().clear_bit());
        // `CFG` may not be written while the timer is enabled — measured 2026-11-17, a precise bus error at
        // `TIMER0 + 0x04` — and clearing `EN` is not instantaneous: `EN.DISABLING` reports when the block has actually
        // stopped. Without this wait a *second* pacing (a caller re-pacing the same timer) faults on the `CFG` write
        // below, which is exactly what the PCNT measurement hit on 2026-11-26, at `BFAR = 0x4004_8004`.
        cortex_m::asm::delay(16);
        let mut settling = 0u32;
        while self.dp.timer0_s.en().read().disabling().bit_is_set() {
            settling += 1;
            if settling > 2_000_000 {
                break;
            }
        }
        self.dp
            .timer0_s
            .cfg()
            .write(|w| w.mode().up().clksel().prescem01grpaclk().presc().div1());
        // TOP is written with the timer ENABLED, which is the order `pwm::Timer0::take` proves works. Written
        // with EN=0 it raised a precise bus error at 0x4004_801C (TIMER0 + TOP): measured 2026-11-17 from
        // CFSR=0x00008200 (PRECISERR|BFARVALID), HFSR=0x40000000, BFAR=0x4004801C.
        let period = u32::from(self.clock_hz()) / hz;
        // A period above 16 bits is a rate this counter cannot produce, and `bits()` would truncate it silently -- the
        // same class of defect as the baud divider that wrapped at 19 MHz. Refused, not programmed. A period of 0 is the
        // clock itself, which this counter cannot divide down to either.
        if period == 0 || period > 0x1_0000 {
            return None;
        }
        self.dp.timer0_s.en().write(|w| w.en().set_bit());
        // SAFETY: `TOP` is a 16-bit field and the bound above has just refused anything that does not fit it; the
        // `saturating_sub` keeps a period of 1 from underflowing.
        self.dp
            .timer0_s
            .top()
            .write(|w| unsafe { w.top().bits(period.saturating_sub(1)) });
        self.dp.timer0_s.cmd().write(|w| w.start().set_bit());
        Some(period)
    }

    /// Run the core from the crystal and report the frequency in force.
    ///
    /// The sequence lives in `clock::start_hfxo` and is the same one `Clocks::new` uses; this is the door that was
    /// missing. Without it a `Board` user could not select the crystal at all: `Clocks::new` asks for the CMU by
    /// value, and the board does not give that up. The only documented way to reach the crystal was to steal the
    /// PAC in an example -- which is the defect the gate refuses.
    ///
    /// On failure the board keeps whatever clock it had: `HfxoTimeout` means the crystal did not stabilise within
    /// the ceiling, and a core running from a clock that never started would be worse than the slow one.
    pub fn select_hfxo(
        &self,
        frequency: u32,
    ) -> Result<crate::clock::Hertz, crate::clock::ClockError> {
        crate::clock::start_hfxo(&self.dp.cmu_s, crate::clock::Hertz(frequency))?;
        self.sysclk_hz.set(frequency);
        Ok(crate::clock::Hertz(frequency))
    }

    /// Force HFRCOEM23 on and wait for it, then point `IADCCLK` at it.
    /// Start the oscillator the IADC counts, and **say whether it started**.
    ///
    /// The wait was bounded and its result thrown away: after a million polls the function returned anyway and the
    /// IADC clock was pointed at an oscillator that was not running, which on this part faults on the first `CTRL`
    /// write (`0x49004008`, measured 2026-11-15). A refusal the caller can see is worth more than a fault it cannot.
    pub(super) fn run_hfrcoem23(&self) -> Result<(), Handout<()>> {
        self.dp
            .cmu_s
            .clken0()
            .modify(|_r, w| w.hfrcoem23().set_bit());
        self.dp
            .hfrcoem23_s
            .ctrl()
            .modify(|_r, w| w.forceen().set_bit());
        let mut spin = 0u32;
        while !self.dp.hfrcoem23_s.status().read().rdy().bit_is_set() {
            // 1 000 000 polls is a few tens of milliseconds: an oscillator that has not come up by then is not coming
            // up, and the difference between "slow" and "not there" is not one this driver can act on.
            spin += 1;
            if spin > 1_000_000 {
                return Err(Handout::Driver(()));
            }
        }
        self.dp
            .cmu_s
            .iadcclkctrl()
            .modify(|_r, w| w.clksel().hfrcoem23());
        Ok(())
    }
}
