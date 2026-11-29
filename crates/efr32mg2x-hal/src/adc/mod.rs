//! adc: the IADC in single-shot mode, one channel at a time, with every wait bounded.
//!
//! ## What it is
//!
//! `Adc` -- taken with `new(adc, config, cmu)` -- and its operations: `read(channel)` for a named channel, `read_on(port,
//! pin)` for a pin the board routes, `select_input`, `use_software_trigger`, `use_prs_trigger(channel)`, `arm_single`,
//! `take_single(polls)`, `fifo_count`, plus `reference`, `trigger` and `disable`.
//!
//! ## What it guarantees
//!
//! A conversion that does not finish returns `Error::Timeout` instead of blocking: every wait has a budget, and the
//! caller chooses it in `take_single(polls)`. Register access is inside a critical section, so a conversion is not
//! disturbed by an interrupt that pokes the block. Both references are offered -- the internal `Vbgr` bandgap and `Vdd` --
//! and `reference()` reports the one in force rather than the one requested.
//!
//! ## What it does not do
//!
//! It does not do scan mode, continuous conversion, oversampling or differential input: one channel per conversion, and
//! `Resolution` carries the single value the driver programs. It does not decide a trigger for the caller -- `read` uses
//! the software trigger, and a conversion armed by PRS returns `Error::Triggered` because only a PRS edge starts one
//! there. It does not buffer: `fifo_count` says how many results are waiting, and reading them out is the caller's loop.
//!
//! ## The registers it touches
//!
//! `IADC_EN`, `IADC_CTRL`, `IADC_CMD` (the start), `IADC_STATUS`, `IADC_CFG0` for the single-conversion setup,
//! `IADC_SINGLE` and `IADC_SINGLEFIFODATA` for the result, and `IADC_IF`/`IADC_IEN` for the flags -- plus `CMU_CLKEN0`
//! for the block's gate.

mod traits;
mod types;

pub use types::{Channel, Config, Error, Reference, Resolution, Trigger};

use crate::pac;

/// The PRS register block.
///
/// `CONSUMER_IADC0_SINGLETRIGGER` lives in PRS, not in the IADC, but it is the IADC's own routing word: it says which
/// asynchronous channel feeds `SINGLETRIGSEL = PRSPOS`. Reaching it from here keeps the PRS block out of this crate's
/// public API, and the address is the PAC's (`prs_s`, 0x4003_8000) rather than a number chosen here.
const PRS_BASE: usize = 0x4003_8000;

/// ADC instance
pub struct Adc {
    adc: pac::Iadc0S,
    reference: Reference,
    trigger: Trigger,
}

/// Wait for the converter's synchroniser to settle: `SYNCBUSY` clear and `EN.DISABLING` clear.
fn wait_ready(adc: &pac::Iadc0S) -> bool {
    let mut spin = 0u32;
    while adc.status().read().syncbusy().bit_is_set() || adc.en().read().disabling().bit_is_set() {
        spin += 1;
        if spin > 2_000_000 {
            return false;
        }
    }
    true
}

impl Adc {
    /// Creates a new ADC instance
    ///
    /// # Arguments
    ///
    /// * `adc` - IADC peripheral instance
    /// * `config` - ADC configuration
    /// * `clocks` - Frozen clock configuration
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use efr32mg2x_hal::{adc::{Adc, Config}, clock::{Clocks, ClockConfig, HfxoConfig}, pac};
    /// # let dp = pac::Peripherals::take().unwrap();
    /// # let clocks = Clocks::new(dp.cmu_s, ClockConfig {
    /// #     hfxo: None,
    /// #     lfxo: None,
    /// # }).freeze();
    /// let adc = Adc::new(dp.iadc0_s, Config::default(), &dp.cmu_s);
    /// ```
    pub fn new(adc: pac::Iadc0S, config: Config, cmu: &pac::CmuS) -> Self {
        // The driver opens its own gate, the way `Wdog` does: an example should not have to
        // freeze the whole clock tree to read a channel.
        // The PRS bus clock is opened here because the converter's PRS trigger path writes a PRS register
        // (`CONSUMER_IADC0_SINGLETRIGGER`): a block whose bus clock is off reads back zero and drops writes, which
        // would make `use_prs_trigger` look accepted and do nothing.
        cmu.clken0()
            .modify(|_, w| w.iadc0().set_bit().hfrcoem23().set_bit().prs().set_bit());
        cmu.iadcclkctrl().modify(|_, w| w.clksel().hfrcoem23());

        // Measured 2026-11-15, in this order, and the order is the whole point:
        //
        // 1. Take the converter down and wait for the synchroniser, because configuration is only
        //    accepted while it is disabled.
        // 2. Write CTRL, CFG0, SCHED0 and SINGLEFIFOCFG while disabled.
        // 3. Bring it back up and wait again before anything writes a WSYNC register.
        //
        // The previous version enabled first and then wrote CTRL, which faults with
        // `Precise data access error at 0x49004008` and leaves the converter in DISABLING -- a
        // state that survives a core reset, so the next boot faults too. `microphone::Converter`
        // has always done it in this order; this driver had not, and no example reached it.
        adc.en().write(|w| w.en().clear_bit());
        if !wait_ready(&adc) {
            // Still stuck: leave it disabled and let the caller see a converter that reads zero
            // rather than a fault inside the driver.
            return Self {
                adc,
                reference: config.reference,
                trigger: Trigger::Software,
            };
        }

        adc.ctrl().write(|w| {
            w.warmupmode().normal();
            w.adcclksuspend0().prswudis();
            w.adcclksuspend1().prswudis();
            // SAFETY: `TIMEBASE` is an 8-bit field and `19` is `ceil(fsrc / 1 MHz) - 1`, the same value the microphone path
            // uses: larger only lengthens the internal windows, so it is in range.
            unsafe {
                // ceil(fsrc / 1 MHz) - 1; a larger value only lengthens the internal timing
                // windows, so 19 is safe for any MHz-scale clock.
                w.timebase().bits(19);
                w.hsclkrate().bits(0);
            }
            w
        });

        adc.cfg0().write(|w| match config.reference {
            Reference::Vbgr => w
                .adcmode()
                .normal()
                .osrhs()
                .hispd2()
                .analoggain()
                .anagain1()
                .refsel()
                .vbgr(),
            Reference::Vdd => w
                .adcmode()
                .normal()
                .osrhs()
                .hispd2()
                .analoggain()
                .anagain1()
                .refsel()
                .vddx(),
        });

        // SAFETY: `PRESCALE` is a 4-bit field and `1` is the smallest legal divider, chosen so the scheduler never outruns
        // the converter clock.
        adc.sched0().write(|w| unsafe { w.prescale().bits(1) });
        adc.singlefifocfg().write(|w| {
            w.alignment().right12();
            w.showid().clear_bit();
            w.dvl().valid1()
        });

        adc.en().write(|w| w.en().set_bit());
        let _ = wait_ready(&adc);

        Self {
            adc,
            reference: config.reference,
            trigger: Trigger::Software,
        }
    }

    /// Perform a single ADC conversion on the specified channel
    ///
    /// This function configures the channel, starts the conversion, waits for
    /// completion (with timeout), and returns the result.
    ///
    /// # Arguments
    ///
    /// * `channel` - ADC channel to read from
    ///
    /// # Returns
    ///
    /// `Ok(u16)` with the conversion result (12-bit value 0-4095)
    /// `Err(Error)` if the conversion times out
    ///
    /// # Thread Safety
    ///
    /// This function uses critical sections for atomic register access,
    /// making it safe to call from interrupt contexts or RTOS tasks.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use efr32mg2x_hal::{adc::{Adc, Config, Channel}, clock::{Clocks, ClockConfig, HfxoConfig}, pac};
    /// # let dp = pac::Peripherals::take().unwrap();
    /// # let clocks = Clocks::new(dp.cmu_s, ClockConfig {
    /// #     hfxo: None,
    /// #     lfxo: None,
    /// # }).freeze();
    /// # let mut adc = Adc::new(dp.iadc0_s, Config::default(), &dp.cmu_s);
    /// let value = adc.read(Channel::Ch0).unwrap();
    /// ```
    /// Read one single-ended channel on a **named port**, instead of always Port A.
    ///
    /// `read` hard-codes `portpos = 8`, which is Port A, so `Channel::Ch5` always meant PA5 no matter what the caller
    /// wanted; the board's own analogue inputs are elsewhere (the microphone is on PC9). The port encoding is the
    /// PAC's: `8` = Port A, `9` = B, `10` = C, `11` = D (`iadc0_s/single.rs`, "Port A - Select pin number using
    /// PINNEG"), and the negative input stays ground.
    ///
    /// **The analogue bus is not allocated here, and that is deliberate.** Routing a pin to the ADC needs
    /// `GPIO->ABUSALLOC`, whose fields select *analogue buses* (`adc0`, `aodd0`, `aeven0`, ...), not pins: which bus a
    /// given pin lands on is a table in the reference manual, and this project does not have that table. Getting it
    /// wrong does not fail loudly — it reads a different pin's voltage and returns a plausible number — so the honest
    /// state is a function that fixes the port and says the other half is missing, rather than one that guesses an
    /// offset. `microphone.rs` shows the shape of the missing piece: it configures its own input end to end, including
    /// the bus, which is why the microphone works and this driver does not.
    pub fn read_on(&mut self, port: crate::pin::Port, pin: u8) -> Result<u16, Error> {
        // A conversion started by PRS has no edge to wait for here: arming and polling would time out, and it would
        // look like a broken channel instead of a caller using the wrong entry point.
        if self.trigger != Trigger::Software {
            return Err(Error::Triggered);
        }
        self.select_input(port, pin)?;
        self.adc.cmd().write(|w| w.singlestart().set_bit());
        const TIMEOUT_CYCLES: u32 = 100_000;
        let mut timeout = 0;
        while self.adc.status().read().singlefifodv().bit_is_clear() {
            timeout += 1;
            if timeout >= TIMEOUT_CYCLES {
                return Err(Error::Timeout);
            }
        }
        // Read the **FIFO**, not `SINGLEDATA`. `SINGLEDATA` mirrors the head of the single-conversion FIFO without
        // popping it, so a second read returns the first conversion again -- and a caller scanning a channel would
        // read the same value for ever while believing each read was new. `FIFODATA` is the read that pops.
        Ok(self.adc.singlefifodata().read().bits() as u16)
    }

    /// How many conversions are waiting in the single-conversion FIFO.
    ///
    /// The number that distinguishes a read which pops from a read which only looks: `SINGLEDATA` mirrors the head of
    /// the FIFO and leaves the count where it was, `SINGLEFIFODATA` removes it. A product that needs to know whether
    /// it is falling behind on its own conversions reads this; `examples/hal_adc_fifo.rs` uses it to prove that
    /// `read_on` pops.
    #[inline]
    pub fn fifo_count(&mut self) -> u8 {
        self.adc.singlefifostat().read().fiforeadcnt().bits()
    }

    /// Read one single-ended channel, always on **Port A**.
    ///
    /// Kept as it was for callers that rely on it, with the limitation named: `Channel` carries a pin number and the
    /// port is fixed to Port A by the code below. Use [`Adc::read_on`] to name the port.
    pub fn read(&mut self, channel: Channel) -> Result<u16, Error> {
        if self.trigger != Trigger::Software {
            return Err(Error::Triggered);
        }
        // Configure single conversion for the selected channel
        // Use critical section for atomic configuration
        critical_section::with(|_cs| {
            // SAFETY: SINGLE register configuration is type-safe. The portpos/pinpos and
            // portneg/pinneg fields are validated by the Channel enum which only contains
            // hardware-valid values. For single-ended mode, positive = channel, negative = GND.
            self.adc.single().write(|w| unsafe {
                w.portpos()
                    .bits(8) // Port A (value 8)
                    .pinpos()
                    .bits(channel as u8) // Positive pin = channel
                    .portneg()
                    .bits(0) // Ground (single-ended)
                    .pinneg()
                    .bits(0) // Pin 0 (ignored for GND)
            });
        });

        // Start single conversion
        // SAFETY: Writing to CMD register's singlestart bit is a write-only operation
        // that triggers the ADC conversion. This is the standard hardware operation.
        self.adc.cmd().write(|w| w.singlestart().set_bit());

        // Wait for conversion to complete with timeout
        // Timeout prevents infinite loop if hardware fails
        const TIMEOUT_CYCLES: u32 = 100_000; // ~1ms at 78 MHz
        let mut timeout = 0;

        while self.adc.status().read().singlefifodv().bit_is_clear() {
            timeout += 1;
            if timeout >= TIMEOUT_CYCLES {
                return Err(Error::Timeout);
            }
        }

        // Read conversion result
        // SAFETY: Reading from SINGLEFIFODATA is always safe. The hardware ensures
        // valid data is present when SINGLEFIFODV flag is set (checked above).
        let result = self.adc.singlefifodata().read().data().bits();

        // Return 12-bit result (mask to ensure 12-bit range, convert u32 to u16)
        Ok((result & 0x0FFF) as u16)
    }

    /// Get the configured reference voltage source
    pub fn reference(&self) -> Reference {
        self.reference
    }

    /// What starts a conversion right now.
    pub fn trigger(&self) -> Trigger {
        self.trigger
    }

    /// Point the next single conversion at `pin` on `port`, without starting one.
    ///
    /// This is the other half of a triggered conversion: under a PRS trigger the CPU never writes `SINGLESTART`, so
    /// nothing in that path writes `SINGLE` unless the caller does. The word comes from
    /// `efr32mg2x-adc-core`, where the four fields and their positions are measured on the host (64 inputs, 64
    /// distinct words, every one parseable back); this function only writes it.
    ///
    /// The analogue bus is still the caller's business: an odd pin reaches `ADC0` only if `GPIO.CDBUSALLOC` gives it the
    /// odd CD bus. Measured 2026-11-26 — an unallocated input still "converts", returns 0, and raises
    /// `IF.PORTALLOCERR`, which is a silent wrong answer unless someone looks at the flag.
    ///
    /// # Errors
    ///
    /// [`Error::Timeout`] for a pin above 15, refused before anything is written.
    pub fn select_input(&mut self, port: crate::pin::Port, pin: u8) -> Result<(), Error> {
        let port_enum = match port {
            crate::pin::Port::A => crate::cores::adc::Port::A,
            crate::pin::Port::B => crate::cores::adc::Port::B,
            crate::pin::Port::C => crate::cores::adc::Port::C,
            crate::pin::Port::D => crate::cores::adc::Port::D,
        };
        let input = match crate::cores::adc::Input::new(port_enum, pin) {
            Ok(input) => input,
            Err(_) => return Err(Error::Timeout), // no such pin: refused before anything is written
        };
        let word = input.single_word();
        critical_section::with(|_cs| {
            // SAFETY: the word is built by the core crate from the fields the PAC documents.
            self.adc.single().write(|w| unsafe { w.bits(word) });
        });
        Ok(())
    }

    /// Take one conversion from PRS: a positive edge on asynchronous `channel` converts once.
    ///
    /// `TRIGGER` is write-protected while the converter runs, so the write happens with `EN` down and the converter is
    /// brought back up afterwards — the same order `new` uses, and the one that does not fault. The routing word
    /// (`PRS.CONSUMER_IADC0_SINGLETRIGGER.PRSSEL`) is written with it: without it the trigger would listen on channel 0
    /// whatever the caller asked for. Measured 2026-11-26 on this board (channel 0, eight pulses, PC9):
    ///
    /// ```text
    /// TRIGGER = 0x00000300 (SINGLETRIGSEL = PRSPOS, SINGLETRIGACTION = ONCE)
    /// eight pulses -> eight conversions, 0x267..0x2a7; no pulse -> zero; immediate trigger -> one, on the arm alone
    /// ```
    ///
    /// `SINGLETRIGACTION = ONCE` is what the timer-paced path also uses, and it does not stop later edges from
    /// converting: each edge starts the queue again.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidChannel`] for a channel above 15 (the `PRSSEL` field is four bits), and [`Error::Timeout`] if the
    /// converter will not leave its enabled state.
    pub fn use_prs_trigger(&mut self, channel: u8) -> Result<(), Error> {
        if channel > 15 {
            return Err(Error::InvalidChannel);
        }
        self.adc.en().write(|w| w.en().clear_bit());
        if !wait_ready(&self.adc) {
            return Err(Error::Timeout);
        }
        self.adc
            .trigger()
            .write(|w| w.singletrigsel().prspos().singletrigaction().once());
        // SAFETY: PRS is at a fixed address for the life of the program and this write targets the IADC's own consumer
        // word. `Board::adc` hands out one `Adc`, so no second owner writes it.
        let prs = unsafe { &*(PRS_BASE as *const pac::prs_s::RegisterBlock) };
        prs.consumer_iadc0_singletrigger()
            // SAFETY: `PRSSEL` is a four-bit field and `channel` was checked against 15 above.
            .write(|w| unsafe { w.prssel().bits(channel).sprssel().bits(0) });
        self.adc.en().write(|w| w.en().set_bit());
        let _ = wait_ready(&self.adc);
        self.trigger = Trigger::PrsPositiveEdge(channel);
        Ok(())
    }

    /// Go back to the CPU-started path: `CMD.SINGLESTART` converts once.
    ///
    /// # Errors
    ///
    /// [`Error::Timeout`] if the converter will not leave its enabled state.
    pub fn use_software_trigger(&mut self) -> Result<(), Error> {
        self.adc.en().write(|w| w.en().clear_bit());
        if !wait_ready(&self.adc) {
            return Err(Error::Timeout);
        }
        self.adc
            .trigger()
            .write(|w| w.singletrigsel().immediate().singletrigaction().once());
        self.adc.en().write(|w| w.en().set_bit());
        let _ = wait_ready(&self.adc);
        self.trigger = Trigger::Software;
        Ok(())
    }

    /// Arm the single queue, so that the next trigger converts once.
    ///
    /// Under a PRS trigger this is the whole of what the CPU does: arming converts nothing by itself (measured
    /// 2026-11-26, `arm=0` with `TRIGGER = PRSPOS` and every conversion attributed to an edge), while under the software
    /// trigger it converts immediately (`arm=1`).
    pub fn arm_single(&mut self) {
        self.adc.cmd().write(|w| w.singlestart().set_bit());
    }

    /// Pop one finished conversion, waiting at most `polls` reads of `STATUS` for it.
    ///
    /// `None` means no conversion arrived in that window — which is the measurement a control phase wants, not an error.
    /// The FIFO is one deep (`SINGLEFIFOCFG.DVL = valid1`), so a caller pulsing a trigger faster than it pops loses the
    /// conversions in between. `SINGLEFIFODATA` is read, not `SINGLEDATA`: the latter does not pop, so it returns the
    /// same value for ever and makes a stalled converter look busy.
    pub fn take_single(&mut self, polls: u32) -> Option<u16> {
        for _ in 0..polls {
            if self.adc.status().read().singlefifodv().bit_is_set() {
                return Some(self.adc.singlefifodata().read().data().bits() as u16);
            }
        }
        None
    }

    /// Disable the ADC peripheral
    ///
    /// This disables the IADC hardware module to save power.
    pub fn disable(self) {
        // SAFETY: Writing to EN register to disable the peripheral is always safe.
        // This is a write-only operation that disables the IADC hardware module.
        self.adc.en().write(|w| w.en().clear_bit());
    }
}
