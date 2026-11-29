//! timers: TIMER1 to TIMER4, TIMER0 as a counter or a PWM, and the repacing trap that comes with the second write.

use super::*;

use efr32mg2x_pac as pac;

impl Board {
    /// `TIMER1`, handed out with its own claim so two owners cannot pace the same counter.
    ///
    /// This is the first instance `timer::TimerN` can be built for at all. Until now every `Board` hand-out built its
    /// driver from a clock in hertz, and the timer driver's only constructor wanted a `FrozenClocks` the board does not
    /// keep — so `TIMER1`–`TIMER4` compiled, were documented, and were reachable from nowhere. See
    /// [`crate::timer::Timer1::new_at`], which is the same constructor without the clock handle.
    ///
    /// No pin is routed: a timer that only counts and compares needs no pad, and routing one would claim a pin the
    /// caller did not ask for.
    pub fn timer1(
        &self,
        config: crate::timer::Config,
    ) -> Result<crate::timer::Timer1, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer1)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.timer1().set_bit());
        if !self.open_timer_branch() {
            return Err(Handout::Driver(()));
        }
        // SAFETY: the board owns the PAC tree, and this is the single hand-out of TIMER1.
        Ok(crate::timer::Timer1::new_at(
            unsafe { pac::Timer1S::steal() },
            config,
            self.sysclk_hz.get(),
        ))
    }

    /// `TIMER2` — the same driver and the same claim discipline as [`Board::timer1`].
    pub fn timer2(
        &self,
        config: crate::timer::Config,
    ) -> Result<crate::timer::Timer2, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer2)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.timer2().set_bit());
        if !self.open_timer_branch() {
            return Err(Handout::Driver(()));
        }
        // SAFETY: the board owns the PAC tree, and this is the single hand-out of TIMER2.
        Ok(crate::timer::Timer2::new_at(
            unsafe { pac::Timer2S::steal() },
            config,
            self.sysclk_hz.get(),
        ))
    }

    /// `TIMER3` — the same driver and the same claim discipline as [`Board::timer1`].
    pub fn timer3(
        &self,
        config: crate::timer::Config,
    ) -> Result<crate::timer::Timer3, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer3)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.timer3().set_bit());
        if !self.open_timer_branch() {
            return Err(Handout::Driver(()));
        }
        // SAFETY: the board owns the PAC tree, and this is the single hand-out of TIMER3.
        Ok(crate::timer::Timer3::new_at(
            unsafe { pac::Timer3S::steal() },
            config,
            self.sysclk_hz.get(),
        ))
    }

    /// `TIMER4` — the same driver and the same claim discipline as [`Board::timer1`].
    pub fn timer4(
        &self,
        config: crate::timer::Config,
    ) -> Result<crate::timer::Timer4, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer4)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.timer4().set_bit());
        if !self.open_timer_branch() {
            return Err(Handout::Driver(()));
        }
        // SAFETY: the board owns the PAC tree, and this is the single hand-out of TIMER4.
        Ok(crate::timer::Timer4::new_at(
            unsafe { pac::Timer4S::steal() },
            config,
            self.sysclk_hz.get(),
        ))
    }

    /// Bring up the branch clock the `TIMER` block counts from, the way `pwm::Timer0::take` learned to do it.
    ///
    /// Measured 2026-11-27, and it cost a flash to find out: gating `CLKEN0.TIMEn` alone is not enough. The first write
    /// to `TIMER1`'s `EN` with the branch clock not running was a **precise bus fault at `0x4004c004`** —
    /// `Escalated BusFault (Precise data access error)` in the fault trace. `EM01GRPACLK` has to be pointed at a
    /// running oscillator, and the oscillator has to be forced on: a selector aimed at an oscillator that nobody turned
    /// on gives a timer that does not count, with no error anywhere.
    ///
    /// Returns `false` if `HFRCOEM23` never reports ready, which is the one failure here that is not a bus fault.
    fn open_timer_branch(&self) -> bool {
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
            spin += 1;
            if spin > 1_000_000 {
                return false;
            }
        }
        self.dp
            .cmu_s
            .em01grpaclkctrl()
            .modify(|_r, w| w.clksel().hfrcoem23());
        true
    }

    /// The raw TIMER0 counter, for a probe that has to answer "does the timer run at all".
    ///
    /// Reads `CNT` only: no configuration, no side effects. It exists so that a fault in the pacing code can be
    /// separated from a timer that was never clocked — the two look identical from the mailbox.
    pub fn timer0_counter(&self) -> u32 {
        self.dp.timer0_s.cnt().read().bits()
    }

    /// TIMER0 as a free-running 16-bit counter in the `EM01GRPACLK` group, with that group's source left alone.
    ///
    /// `pace_microphone` is the board's other door to a free-running TIMER0 and, on the way, it points
    /// `EM01GRPACLK` at `HFRCOEM23`. That is right for the IADC's trigger and wrong for an instrument that wants to
    /// count *other* members of the group: the source has to be the caller's choice, so this configures the timer and
    /// nothing else. `clock::sources::em01_select` decides what is being counted.
    ///
    /// Returns `true` when `CNT` moved, so an oscillator that never arrives is a `false` rather than a plausible
    /// count of zeros. The probe is a bounded wait of about 50 ms at 19 MHz, long enough for the slowest source the
    /// group has and short enough that a stopped timer reports instead of hanging.
    ///
    /// # Errors
    ///
    /// [`Handout::Taken`] when another owner already has TIMER0 (`pwm_on`, `buzzer_on`, `pace_microphone`).
    pub fn timer0_free_running(&self, top: u16) -> Result<bool, Handout<()>> {
        self.timer0_free_running_prescaled(top, 0)
    }

    /// The same counter with its prescaler chosen by the caller, `divide_log2` being the number of halvings.
    ///
    /// `0` is the counter undivided, which wraps every 1.7 ms at the crystal and is therefore useless for timing
    /// anything a blocking call does: the caller cannot poll while it is blocked, and a 200 ms delay is 116 wraps it
    /// would have to count. `10` divides the 39 MHz crystal by 1024, which puts one count at 26.3 us and a full
    /// 16-bit wrap at 1.72 s -- one reading, no ambiguity. Values above 10 are clamped to `DIV1024`, the largest the
    /// register has.
    ///
    /// # Errors
    ///
    /// [`Handout::Taken`] when another owner already has TIMER0, exactly as [`Board::timer0_free_running`].
    pub fn timer0_free_running_prescaled(
        &self,
        top: u16,
        divide_log2: u8,
    ) -> Result<bool, Handout<()>> {
        use efr32mg2x_pac::timer0_s::cfg::Presc;
        let presc = match divide_log2 {
            0 => Presc::Div1,
            1 => Presc::Div2,
            2 => Presc::Div4,
            3 => Presc::Div8,
            4 => Presc::Div16,
            5 => Presc::Div32,
            6 => Presc::Div64,
            7 => Presc::Div128,
            8 => Presc::Div256,
            9 => Presc::Div512,
            _ => Presc::Div1024,
        };
        self.claim(crate::cores::slots::Slot::Timer0)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_r, w| w.timer0().set_bit());
        // Same order `pace_microphone` uses and paid for: the lock key, `EN` down, wait out `EN.DISABLING`, `CFG`,
        // `EN` up, `TOP` (which is only writable with the timer enabled -- measured 2026-11-17, `BFAR = 0x4004_801C`),
        // then `CMD.START`.
        self.dp
            .timer0_s
            .lock()
            // SAFETY: `LOCKKEY` is a 16-bit field and `0xCE80` is the unlock sequence the reference manual gives.
            .write(|w| unsafe { w.lockkey().bits(0xCE80) });
        self.dp.timer0_s.en().write(|w| w.en().clear_bit());
        cortex_m::asm::delay(16);
        let mut settling = 0u32;
        while self.dp.timer0_s.en().read().disabling().bit_is_set() {
            settling += 1;
            if settling > 2_000_000 {
                break;
            }
        }
        self.dp.timer0_s.cfg().write(|w| {
            w.mode()
                .up()
                .clksel()
                .prescem01grpaclk()
                .presc()
                .variant(presc)
        });
        self.dp.timer0_s.en().write(|w| w.en().set_bit());
        self.dp
            .timer0_s
            .top()
            // SAFETY: `top` is a `u16` and `TOP` is a 16-bit field, so the write cannot exceed it.
            .write(|w| unsafe { w.top().bits(u32::from(top)) });
        self.dp.timer0_s.cmd().write(|w| w.start().set_bit());

        let first = self.timer0_counter() as u16;
        for _ in 0..200_000u32 {
            if (self.timer0_counter() as u16) != first {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// TIMER0 on the pin the caller names, calibrated but undecided about what it means.
    ///
    /// `None` when the counter does not move — a clock that is not running.
    pub fn timer0_on(
        &self,
        port: crate::pin::Port,
        pin: u8,
    ) -> Result<crate::pwm::Timer0<'_>, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer0)
            .map_err(Handout::Taken)?;
        crate::pwm::Timer0::take(&self.dp, port, pin, self.sysclk_hz.get())
            .ok_or(Handout::Driver(()))
    }

    /// A PWM channel on the pin the caller names, at `freq_hz`, dark.
    ///
    /// This is the call an example should reach for: the PAC is taken once, by `take()`, and a
    /// HAL example that writes `pac::Peripherals::steal()` is a HAL that failed to hand out what
    /// it already owns.
    pub fn pwm_on(
        &self,
        port: crate::pin::Port,
        pin: u8,
        freq_hz: u32,
    ) -> Result<crate::pwm::Pwm<'_>, Handout<()>> {
        let timer = self.timer0_on(port, pin)?;
        Ok(crate::pwm::Pwm::new(timer, freq_hz))
    }

    /// Claim TIMER0 without configuring it, for a driver that lives outside this crate.
    ///
    /// `buzzer_on` used to do the claim and the construction together; the construction left with the part driver, and
    /// the claim is the half the board is the only one able to make -- it is what knows TIMER0 may already be a PWM.
    pub fn claim_timer0(&self) -> Result<(), Handout<()>> {
        self.claim(crate::cores::slots::Slot::Timer0)
            .map_err(Handout::Taken)
    }
}
