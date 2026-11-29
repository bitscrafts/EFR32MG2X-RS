//! sleep: entering EM2, and leaving it.
//!
//! ## What it is
//!
//! `Sleep`, handed out by the board, with `keep_debugger` and `enter`.
//!
//! ## What it guarantees
//!
//! `enter` sets `SLEEPDEEP`, executes `wfi`, and clears `SLEEPDEEP` afterwards, so the next `wfi` someone writes by hand
//! does not fall into EM2 without knowing it. Entering EM2 is not sleeping: it turns the high-frequency clock off and
//! leaves the part dependent on an interrupt that is already armed, and a loose `wfi` with `SLEEPDEEP` set and no
//! wake-up source leaves the device asleep until its reset -- which, seen from outside, is a board that died.
//!
//! ## What it does not do
//!
//! It does not arm a wake-up source. The caller has to have the interrupt enabled in the peripheral **and** in the
//! `NVIC` before entering, or the `wfi` does not return. That is deliberate: choosing the wake-up source is the
//! product's decision, and a `sleep_ms` that decided for us would be the class of assumption the `19_000_000` was
//! hiding in the timer driver. It also does not guard entry against the rest of the system -- see the registers below.
//!
//! ## The registers it touches
//!
//! `EMU_CTRL.EM2DBGEN`, set by `keep_debugger`: with it clear the debug connection dies in EM2 and does not come back
//! with the board running, which costs microamps to avoid and buys the ability to look. And `SCB_SCR.SLEEPDEEP` in the
//! core's system control block, borrowed with `Peripherals::steal` for the same reason `pwm` does it for the DWT: the
//! `SCB` is not in this chip's peripheral layer, and threading a `&mut SCB` through the call chain to set one bit does
//! not make it safer. On this series the `EMU` has no EM2 lock -- what prevents entry is the state of the rest of the
//! system, not a bit.

use crate::pac;

/// Entering EM2 and leaving it.
pub struct Sleep<'a> {
    emu: &'a pac::emu_ns::RegisterBlock,
}

impl<'a> Sleep<'a> {
    pub(crate) fn new(emu: &'a pac::emu_ns::RegisterBlock) -> Self {
        Self { emu }
    }

    /// Keeps the debug connection alive while the core is in EM2.
    ///
    /// Without it `probe-rs` loses the target on the first sleep and what you observe is a silent board -- which is
    /// indistinguishable from a broken one. Keeping it costs microamps and buys the ability to look.
    pub fn keep_debugger(&self) {
        self.emu.ctrl().modify(|_, w| w.em2dbgen().set_bit());
    }

    /// Sleeps in EM2 until an armed interrupt wakes the core.
    ///
    /// It does not return without an interrupt: the caller has to have one enabled in the peripheral and in the
    /// `NVIC`.
    pub fn enter(&self) {
        // `cortex_m::Peripherals::steal` is what `pwm` already does for the DWT: the `SCB` does not come in this chip's
        // PAC, and threading a `&mut SCB` through the whole call chain to set one bit does not make it safer.
        // SAFETY: `Board` took `cortex_m::Peripherals` once and keeps it; the `SCB` is not part of this chip's PAC, so
        // it is borrowed here and only `SCR.SLEEPDEEP` is touched -- the one bit this crate writes on that block.
        let mut scb = unsafe { cortex_m::Peripherals::steal() }.SCB;
        scb.set_sleepdeep();
        cortex_m::asm::wfi();
        // Cleared afterwards: an accidental entry into EM2 later would be a silent defect.
        scb.clear_sleepdeep();
    }
}
