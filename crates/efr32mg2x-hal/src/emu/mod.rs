//! emu: the energy-mode door, the voltage scale and the two reads that say where the part actually is.
//!
//! ## What it is
//!
//! `Emu` -- taken with `new(emu_s)` -- with `enter_em1`, `enter_em2(config)`, `set_em01_voltage_scale`, `voltage_scale`,
//! `em2_entered` and `is_locked`. The settings and error types are in `types.rs`.
//!
//! ## What it guarantees
//!
//! `enter_em2` writes `EM23VSCALE` and `EM2DBGEN` in one critical section and then hands the sleep to `Sleep::enter`, so
//! there is **one** implementation of the entry: this method used to write `SCR` through a raw pointer, set `1 << 2` by
//! hand and clear it afterwards, while `sleep.rs` did the same three steps through the typed API -- two doors into EM2
//! means the one that gains a fix is the one somebody reads last. `em2_entered` reads `STATUS.EM2ENTERED`, which is how a
//! caller finds out where the part went instead of trusting that it went.
//!
//! ## What it does not do
//!
//! EM3 and EM4 are not offered: no door in this module reaches them, so there is nothing here to measure. The register
//! work exists in the peripheral layer; what is missing is the sequence that returns from each without losing the debug
//! session, and a method that claimed it would be a claim. It does not arm wake-up sources (the caller enables the
//! interrupt in the peripheral and in the `NVIC`, or the `wfi` does not return), and it does not lower the EM0/EM1
//! voltage unless `set_em01_voltage_scale` is called -- the default stays at `Vscale2`.
//!
//! ## The registers it touches
//!
//! `EMU_CTRL` -- `EM23VSCALE`, a two-bit field with three legal values, and `EM2DBGEN`, the debug gate; `EMU_CMD` for the
//! EM0/EM1 voltage transition; `EMU_STATUS` for `EM2ENTERED` and `LOCK`. The sleep itself touches `SCB_SCR.SLEEPDEEP`,
//! through `sleep`.

mod types;
pub use types::*;

use crate::pac;

/// EMU (Energy Management Unit)
///
/// Owns the EMU peripheral and provides methods for energy mode transitions
/// and voltage scaling.
///
/// # Ownership
///
/// This struct takes ownership of the `EMU_S` peripheral, ensuring exclusive
/// access and preventing multiple mutable references.
pub struct Emu {
    _emu: pac::EmuS,
}

impl Emu {
    /// Creates a new EMU instance
    ///
    /// Takes ownership of the EMU peripheral.
    ///
    /// # Arguments
    ///
    /// * `emu` - The EMU peripheral from PAC
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let dp = pac::Peripherals::take().unwrap();
    /// let emu = Emu::new(dp.emu_s);
    /// ```
    pub fn new(emu: pac::EmuS) -> Self {
        Self { _emu: emu }
    }

    /// Enter EM1 (Sleep Mode)
    ///
    /// Enters Energy Mode 1 where the CPU is stopped but peripherals continue
    /// to run. The device wakes on any interrupt.
    ///
    /// # Power Consumption
    ///
    /// Typical: ~50 µA (depends on peripherals enabled)
    ///
    /// # Wake Sources
    ///
    /// Any enabled interrupt can wake the device from EM1.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// emu.enter_em1();  // CPU stopped, wakes on interrupt
    /// // Execution continues here after wake
    /// ```
    ///
    /// # Safety
    ///
    /// This function uses WFI (Wait For Interrupt) which is safe to call.
    /// The ARM Cortex-M SCB SLEEPDEEP bit is cleared to ensure EM1 entry.
    pub fn enter_em1(&self) {
        // SAFETY: Accessing SCB to clear SLEEPDEEP bit is safe.
        // This ensures we enter EM1 (sleep) instead of EM2 (deep sleep).
        cortex_m::interrupt::free(|_| {
            let scb = unsafe { &*cortex_m::peripheral::SCB::PTR };
            // SAFETY: `SCR` is a raw `u32` on the SCB; only `SLEEPDEEP` (bit 2) is cleared, and the read-modify-write leaves the
            // rest of the register as the core had it.
            unsafe {
                // Clear SLEEPDEEP bit (bit 2) in SCR register
                scb.scr.modify(|scr| scr & !(1 << 2));
            }
        });

        // SAFETY: WFI instruction is safe. CPU will wake on any interrupt.
        cortex_m::asm::wfi();
    }

    /// Enter EM2 (Deep Sleep Mode)
    ///
    /// Enters Energy Mode 2 where major power savings are achieved by stopping
    /// the CPU and most peripherals. Only specific peripherals and clocks remain
    /// active (LFXO, LFRCO, BURTC, etc.).
    ///
    /// # Power Consumption
    ///
    /// Typical: ~2 µA (with LFXO and BURTC)
    ///
    /// # Wake Sources
    ///
    /// - GPIO interrupts
    /// - BURTC (Backup Real-Time Counter)
    /// - LETIMER
    /// - Other EM2-capable peripherals
    ///
    /// # Arguments
    ///
    /// * `config` - EM2 configuration (voltage scaling, debug enable)
    ///
    /// # Errors
    ///
    /// Returns `Error::VoltageScaleFailed` if voltage scaling fails.
    /// Returns `Error::Timeout` if voltage scaling times out.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let config = Em2Config {
    ///     voltage_scale: VoltageScale::Vscale1,  // 1.0V
    ///     debug_enable: false,
    /// };
    /// emu.enter_em2(config).expect("EM2 entry failed");
    /// // Execution continues here after wake
    /// ```
    pub fn enter_em2(&self, config: Em2Config) -> Result<(), Error> {
        // Voltage scaling and the debug gate, in one critical section.
        //
        // SAFETY: Critical section ensures atomic register access, and every field written here is one this crate
        // encodes from the manual -- `EM23VSCALE` is two bits with three legal values and `EM2DBGEN` is a gate.
        critical_section::with(|_cs| {
            let emu = unsafe { &(*pac::EmuS::ptr()) };
            emu.ctrl().modify(|_, w| {
                let vscale_bits = match config.voltage_scale {
                    VoltageScale::Vscale0 => 0,
                    VoltageScale::Vscale1 => 1,
                    VoltageScale::Vscale2 => 2,
                };
                // SAFETY: `EM23VSCALE` is a 2-bit field and `vscale_bits` is one of this crate's `VS2`/`VS1`/`VS0`
                // encodings, taken from the manual rather than computed.
                unsafe {
                    w.em23vscale().bits(vscale_bits);
                }
                w.em2dbgen().bit(config.debug_enable)
            });
        });

        // The sleep itself is **one implementation**, and it is `Sleep::enter`. This method used to write `SCR` through
        // a raw pointer, set `1 << 2` by hand and clear it afterwards; `sleep.rs` did the same three steps with
        // `set_sleepdeep`/`clear_sleepdeep`. Two doors into EM2 means the one that gains a fix -- a new wake source, a
        // different `SLEEPDEEP` order -- is the one somebody reads last.
        // SAFETY: `EmuNs` is a zero-sized singleton over a fixed address and this crate already holds it -- the same
        // borrow `sleep.rs` takes for the block it writes. Nothing here reads a value out of it.
        crate::sleep::Sleep::new(unsafe { &*pac::EmuNs::ptr() }).enter();

        Ok(())
    }

    /// Set voltage scaling for EM0/EM1
    ///
    /// Configures the voltage regulator output level for EM0 (Active) and
    /// EM1 (Sleep) modes.
    ///
    /// # Arguments
    ///
    /// * `scale` - Target voltage scaling level
    ///
    /// # Errors
    ///
    /// Returns `Error::VoltageScaleFailed` if the transition fails.
    /// Returns `Error::Timeout` if the transition times out.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// // Lower voltage for power savings in EM0/EM1
    /// emu.set_em01_voltage_scale(VoltageScale::Vscale1)?;
    /// ```
    pub fn set_em01_voltage_scale(&self, scale: VoltageScale) -> Result<(), Error> {
        // SAFETY: Critical section ensures atomic register access.
        // Writing to CMD register initiates voltage scaling transition.
        critical_section::with(|_cs| {
            let emu = unsafe { &(*pac::EmuS::ptr()) };

            // Issue voltage scale command
            match scale {
                VoltageScale::Vscale0 => {
                    // Note: Vscale0 may not be supported for EM0/EM1
                    // Check reference manual for limitations
                    return Err(Error::VoltageScaleFailed);
                }
                VoltageScale::Vscale1 => {
                    // SAFETY: Writing VSCALE1 command is safe
                    emu.cmd().write(|w| w.em01vscale1().set_bit());
                }
                VoltageScale::Vscale2 => {
                    // SAFETY: Writing VSCALE2 command is safe
                    emu.cmd().write(|w| w.em01vscale2().set_bit());
                }
            }

            // Wait for voltage scaling to complete
            const TIMEOUT_CYCLES: u32 = 100_000; // ~1ms at 78 MHz
            let mut cycles = 0;

            while emu.status().read().vscalebusy().bit_is_set() {
                cycles += 1;
                if cycles > TIMEOUT_CYCLES {
                    return Err(Error::Timeout);
                }
            }

            // Check for failure
            if emu.status().read().vscalefailed().bit_is_set() {
                return Err(Error::VoltageScaleFailed);
            }

            Ok(())
        })
    }

    /// Get current voltage scaling level
    ///
    /// Reads the current voltage scaling setting from the STATUS register.
    ///
    /// # Returns
    ///
    /// Current `VoltageScale` level
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let current_vscale = emu.voltage_scale();
    /// ```
    pub fn voltage_scale(&self) -> VoltageScale {
        // SAFETY: Reading STATUS register is safe
        let emu = unsafe { &(*pac::EmuS::ptr()) };

        let vscale_bits = emu.status().read().vscale().bits();

        match vscale_bits {
            0 => VoltageScale::Vscale0,
            1 => VoltageScale::Vscale1,
            2 => VoltageScale::Vscale2,
            _ => VoltageScale::Vscale2, // Default to highest
        }
    }

    /// Check if EM2 was entered
    ///
    /// Returns true if the device has entered EM2 since the last reset.
    ///
    /// # Returns
    ///
    /// `true` if EM2 was entered, `false` otherwise
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// if emu.em2_entered() {
    ///     // EM2 was entered since last reset
    /// }
    /// ```
    pub fn em2_entered(&self) -> bool {
        // SAFETY: Reading STATUS register is safe
        let emu = unsafe { &(*pac::EmuS::ptr()) };
        emu.status().read().em2entered().bit_is_set()
    }

    /// Check if EMU registers are locked
    ///
    /// # Returns
    ///
    /// `true` if registers are locked, `false` if unlocked
    pub fn is_locked(&self) -> bool {
        // SAFETY: Reading STATUS register is safe
        let emu = unsafe { &(*pac::EmuS::ptr()) };
        emu.status().read().lock().is_locked()
    }
}
