//! peripherals: one hand-out method per block the board gives away, each of them refused twice.

use super::*;

use efr32mg2x_pac as pac;

impl Board {
    /// The energy management unit, handed out through the board like every other peripheral: an example outside this
    /// crate must not name a PAC type, and the gate enforces that.
    pub fn emu(&self) -> Result<crate::emu::Emu, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Emu)
            .map_err(Handout::Taken)?;
        // SAFETY: `Board` holds the PAC singletons for the whole program; this hands the EMU out through the board, once,
        // instead of letting a caller `steal()` it behind the board's back.
        Ok(crate::emu::Emu::new(unsafe { pac::EmuS::steal() }))
    }

    /// The watchdog, configured at construction. Same reason as `emu`: no PAC type crosses the crate boundary.
    pub fn wdog(
        &self,
        config: crate::wdog::WdogConfig,
    ) -> Result<crate::wdog::Wdog, Handout<crate::wdog::Error>> {
        self.claim(crate::cores::slots::Slot::Wdog)
            .map_err(Handout::Taken)?;
        // SAFETY: same as `emu`: the board owns the peripherals and gives this one out exactly once.
        crate::wdog::Wdog::new(unsafe { pac::Wdog0Ns::steal() }, config).map_err(Handout::Driver)
    }

    /// The CRC accelerator, for checking an image, a configuration blob or a frame.
    ///
    /// One engine, so one owner: two callers interleaving bytes into `INPUTDATABYTE` would produce one nonsense CRC and
    /// two confident callers.
    pub fn gpcrc(&self, poly: crate::gpcrc::CRCPoly) -> Result<crate::gpcrc::Gpcrc, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Gpcrc)
            .map_err(Handout::Taken)?;
        // The bus clock, before anything touches a register in it: measured 2026-11-25, a GPCRC write with its clock
        // gated is a bus fault, which on this part is a hard fault and a board that never writes a record at all.
        self.dp.cmu_s.clken0().modify(|_, w| w.gpcrc().set_bit());
        // SAFETY: the board owns the peripherals and gives this one out exactly once, through the claim table.
        Ok(unsafe { crate::gpcrc::Gpcrc::new(pac::GpcrcNs::steal(), poly) })
    }

    /// The tick timer, shared by every protocol stack that may run on this radio.
    ///
    /// SYSRTC is one peripheral, so it is handed out here rather than taken by a stack: a second consumer
    /// (Zigbee, Thread, or the application's own scheduler) shares this counter instead of starting another.
    pub fn sysrtc(&self) -> Result<crate::sysrtc::Sysrtc, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Sysrtc)
            .map_err(Handout::Taken)?;
        Ok(crate::sysrtc::Sysrtc::take(
            &self.dp.cmu_ns,
            &self.dp.sysrtc0_ns,
        ))
    }

    /// The DMA controller, which `Board` used to keep to itself.
    ///
    /// It was reachable from the raw peripherals and from nothing else: a program that took a `Board` -- the only entry
    /// point this crate offers -- could not obtain the controller at all, so the DMA examples all reached for the PAC
    /// directly. That is the shape of a HAL that has not handed out what it owns, and it only became visible when a
    /// compile-time soundness check tried to write `board.dma()` and the method did not exist.
    ///
    /// The clock gate is part of the hand-out: the LDMA's bus clock is shut at reset, and a write to an unclocked
    /// peripheral on this family is a bus fault.
    pub fn dma(&self) -> Result<crate::dma::Dma, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Dma)
            .map_err(Handout::Taken)?;
        // `Dma::new` gates LDMA **and** its crossbar, which are separate bits, and the crossbar is the one that makes
        // the first `REQSEL` write a bus fault when it is shut. Nothing is gated here: the constructor owns that, and
        // doing it twice in two places is how one of them drifts.
        // SAFETY: `LdmaS` is a zero-sized singleton that carries no state beyond the fixed peripheral address, and
        // `core::ptr::read` is how the PAC's own `clone`-free hand-off is written elsewhere in this crate. The board
        // holds `dp` for the program's life and hands this slot out once, so there is one reader of it.
        let ldma = unsafe { core::ptr::read(&self.dp.ldma_s as *const _) };
        Ok(crate::dma::Dma::new(ldma))
    }

    /// The low-energy timer: 24-bit counter, two compare channels, and the only timer here that runs in EM2.
    ///
    /// The clock is part of the hand-out because it is part of the measurement: `CLKEN0.LETIMER0` alone is not enough,
    /// the EM23 group branch has no source at reset, and a module without one answers on the bus and never counts. The
    /// branch is pinned to LFRCO here, which is the source the record was taken with.
    ///
    /// Left stopped and with `CTRL.CNTTOPEN` set, so the first `TOP` the caller writes is the top.
    pub fn letimer(&self) -> Result<crate::letimer::Letimer, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Letimer)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.letimer0().set_bit());
        // 32.768 kHz LFRCO: the low-frequency domain the module is designed to run from, and the branch the 2026-11-26
        // measurement used. Selecting a source the part does not have running is the defect this line exists to avoid.
        self.dp
            .cmu_s
            .em23grpaclkctrl()
            .modify(|_, w| w.clksel().lfrco());
        // SAFETY: `Board` holds the PAC singletons for the whole program; this hands LETIMER0 out through the claim table,
        // so no second driver can reach the same registers.
        Ok(unsafe { crate::letimer::Letimer::new(pac::Letimer0Ns::steal()) })
    }

    /// The backup counter, on the LFRCO branch and counting from the first tick after this call.
    ///
    /// Three clocks are part of the hand-out because all three are needed and none of them is on at reset: the bus gate
    /// (`CLKEN0.BURTC`), the source of `LFRCO`'s own gate, and `EM4GRPACLK`'s select. A module with the gate and no
    /// source answers on the bus and never counts -- see `burtc::remove_source`, which is that state on purpose.
    ///
    /// `prescaler` is the power of two the counting clock is divided by: `0` counts at 32768 Hz, `3` at 4096 Hz.
    pub fn burtc(
        &self,
        prescaler: u8,
    ) -> Result<crate::burtc::Burtc, Handout<crate::burtc::Error>> {
        self.claim(crate::cores::slots::Slot::Burtc)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| {
            w.burtc()
                .set_bit()
                // LFRCO's own gate, the same one SYSRTC's take sets: selecting a source that is not running gives a
                // mux that points nowhere.
                .lfrco()
                .set_bit()
        });
        crate::burtc::select_lfrco();
        // SAFETY: `Board` holds the PAC singletons for the whole program; this hands BURTC out through the claim table,
        // so no second driver can reach the same registers.
        unsafe { crate::burtc::Burtc::new(pac::BurtcNs::steal(), prescaler) }
            .map_err(Handout::Driver)
    }

    /// The analogue comparator, with its bus gate already set.
    ///
    /// `ACMP0` is not in `CMU_CLKEN0` with the other analogue blocks: its gate is `CLKEN1.ACMP0`, and with it clear the
    /// first register access is a precise bus fault (`ACMP0_S + 0x04`, measured 2026-11-27). The driver sets it, and the
    /// hand-out exists so the claim table can refuse a second owner of the same input mux.
    pub fn acmp(&self) -> Result<crate::acmp::Acmp0, Handout<crate::acmp::Error>> {
        self.claim(crate::cores::slots::Slot::Acmp0)
            .map_err(Handout::Taken)?;
        // SAFETY: `Board` holds the PAC singletons for the whole program; this hands ACMP0 out through the claim table,
        // so no second driver can reach the same registers.
        crate::acmp::Acmp0::new(unsafe { pac::Acmp0S::steal() }).map_err(Handout::Driver)
    }

    /// The `RADIOAES` crypto block, with its bus gate on.
    ///
    /// The gate is `CMU_CLKEN0.RADIOAES` (bit 2) -- the first bank, unlike `ACMP0`'s. Nothing here touches
    /// `CMU_RADIOCLKCTRL`: the AES engine is in the EM1 power domain with its own bus clock and answers without the
    /// transceiver's clock, which the measurement in `docs/04-reference/AES-KAT-2026-11-27.md` records.
    pub fn aes(&self) -> Result<crate::aes::Aes, Handout<crate::aes::Error>> {
        self.claim(crate::cores::slots::Slot::Aes)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.radioaes().set_bit());
        // SAFETY: `Board` holds the PAC singletons for the whole program; this hands RADIOAES out through the claim
        // table, so no second driver can reach the same registers.
        crate::aes::Aes::new(unsafe { pac::RadioaesS::steal() }).map_err(Handout::Driver)
    }

    /// Entry and exit of EM2, carrying the `EMU` it drives.
    ///
    /// Handed out here for the same reason the timer is: EM2 is where the core stops running from the
    /// high-frequency clock, and the decision to do that belongs to whoever owns the board's clocks.
    pub fn sleep(&self) -> crate::sleep::Sleep<'_> {
        crate::sleep::Sleep::new(&self.dp.emu_ns)
    }

    /// The PRS block, with its bus clock open, for a caller that drives its own trigger.
    ///
    /// Measured 2026-11-26: the IADC converts on a positive edge of an asynchronous PRS channel, and the pulse is a
    /// write to `ASYNC_SWPULSE` that needs no channel configuration. What this hands out is the block and its clock;
    /// [`crate::prs::Prs`] says what it does and does not drive.
    pub fn prs(&self) -> Result<crate::prs::Prs, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Prs)
            .map_err(Handout::Taken)?;
        // The consumer words live in PRS, and a block without its bus clock drops writes: the ADC's triggered path
        // writes `CONSUMER_IADC0_SINGLETRIGGER`, so the gate is opened here, once, for both users.
        self.dp.cmu_s.clken0().modify(|_r, w| w.prs().set_bit());
        // SAFETY: the board owns `Peripherals` and hands PRS out through the claim table, so no second `Prs` exists.
        Ok(unsafe { crate::prs::Prs::new(pac::PrsS::steal()) })
    }

    /// The pulse counter, with its clock open, counting nothing yet.
    ///
    /// `CLKEN1.PCNT0` gates the block and `PCNT0CLKCTRL.CLKSEL` (reset value 1) sends it the `EM23GRPACLK` branch;
    /// that branch has no source of its own at reset, so it is pinned to LFRCO here for the same reason the LETIMER
    /// hand-out pins it — a module with an unsourced branch answers on the bus and never counts. The counted edges
    /// themselves come from S0IN ([`crate::pcnt::Pcnt::use_prs_input`]), not from this branch.
    pub fn pcnt(&self) -> Result<crate::pcnt::Pcnt<'_>, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Pcnt)
            .map_err(Handout::Taken)?;
        // The order the SDK uses (`pcnt_single_oversampling_overflow/src/main.c`): the source oscillator first, then the
        // branch, then the block's own select and gate. Starting from the block and working backwards leaves the
        // branch with no clock, and a block whose clock domain does not advance accepts a command and never completes
        // it -- measured, `SYNCBUSY.CMD` set for 0.7 s with a command pending, see
        // `docs/04-reference/PCNT-COMMAND-NEVER-COMPLETES-2026-11-28.md`.
        self.dp.cmu_s.clken0().modify(|_r, w| w.lfrco().set_bit());
        self.dp
            .cmu_s
            .em23grpaclkctrl()
            .modify(|_r, w| w.clksel().lfrco());
        self.dp
            .cmu_s
            .pcnt0clkctrl()
            .modify(|_r, w| w.clksel().em23grpaclk());
        self.dp.cmu_s.clken1().modify(|_r, w| w.pcnt0().set_bit());
        // SAFETY: `Board` holds the PAC singletons and hands PCNT0 out through the claim table, so no second driver
        // can reach the same registers. The CMU block is lent, not moved, for the clock-select write the driver owns.
        Ok(unsafe { crate::pcnt::Pcnt::new(pac::Pcnt0Ns::steal(), &self.dp.cmu_s) })
    }

    /// The matrix/vector processor, enabled and ready.
    ///
    /// The board hands it out for the same reason it hands out the others: an example outside the PAC must
    /// not name a PAC type, and `Mvp::take` needs both the CMU and the peripheral.
    ///
    /// The non-secure window is used deliberately. In the secure alias the configuration registers read back
    /// as zero from a non-secure image — measured on this board, in `pac_mvp_add`.
    pub fn mvp(&self) -> Result<crate::mvp::Mvp, Handout<crate::mvp::Error>> {
        self.claim(crate::cores::slots::Slot::Mvp)
            .map_err(Handout::Taken)?;
        // SAFETY: the board owns `Peripherals`, so MVP cannot be taken twice; `Mvp::take` still checks that the block
        // answers before it returns, which is what catches a die where this peripheral is absent.
        crate::mvp::Mvp::take(&self.dp.cmu_ns, unsafe { pac::MvpNs::steal() })
            .map_err(Handout::Driver)
    }

    /// The general-purpose ADC, distinct from the microphone's converter.
    ///
    /// `Board::converter()` returns the IADC as the microphone uses it; this one hands out the
    /// channel-oriented driver, so an example outside the PAC never has to name a PAC type.
    ///
    /// The oscillator is forced on here for the same reason it is in `converter()`: measured
    /// 2026-11-15, an IADC whose `IADCCLK` points at a stopped HFRCOEM23 faults on the first
    /// `CTRL` write, at `0x49004008`.
    pub fn adc(&self, config: crate::adc::Config) -> Result<crate::adc::Adc, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Adc)
            .map_err(Handout::Taken)?;
        self.run_hfrcoem23()?;
        // SAFETY: the board owns `Peripherals`; the ADC is handed out through it, so no caller can reach it another way.
        Ok(crate::adc::Adc::new(
            unsafe { pac::Iadc0S::steal() },
            config,
            &self.dp.cmu_s,
        ))
    }

    /// IADC0 claimed, clocked from HFRCOEM23 and ready for a converter driver.
    ///
    /// The microphone driver lives in the board BSP, not here: it belongs to a part on the module. What the chip
    /// owns is the block and its clocking, so that is what this hands out -- the claim, the odd analog bus, the
    /// IADC clock and the oscillator it runs from, with no driver type crossing the crate boundary.
    ///
    /// HFRCOEM23 rather than FSRCO, measured: with IADCCLK from FSRCO the converter's synchroniser never finished
    /// disabling and the following configuration write faulted.
    pub fn iadc0_for_microphone(
        &self,
    ) -> Result<&'static pac::iadc0_s::RegisterBlock, Handout<()>> {
        self.claim(crate::cores::slots::Slot::Adc)
            .map_err(Handout::Taken)?;
        // The analog bus comes first: PC9 is an odd-numbered pin, and an odd pin does not reach ADC0 without it.
        self.allocate_odd_cd_bus();

        self.dp.cmu_s.clken0().modify(|_r, w| w.iadc0().set_bit());
        // One copy of the wait, and it refuses: this path used to have its own inline version that gave up silently.
        self.run_hfrcoem23()?;
        // SAFETY: the block lives at a fixed address for the life of the program, so a `'static` view is literally
        // true -- the same argument `gpio_static` makes. The address is the one the PAC gives for IADC0.
        const IADC0_BASE: usize = 0x4900_4000;
        Ok(unsafe { &*(IADC0_BASE as *const pac::iadc0_s::RegisterBlock) })
    }
}
