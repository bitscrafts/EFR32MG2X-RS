//! clock: the CMU, written so that a peripheral cannot be built against a clock nobody configured.
//!
//! ## What it is
//!
//! The configuration of the clock tree -- which oscillator feeds the core, which feeds the low-frequency domains, and
//! what frequency each of them actually runs at. It is the module every other driver depends on without saying so: a
//! baud rate, an I2C timing and a SysTick reload are all arithmetic on a number that comes from here.
//!
//! ## What it guarantees
//!
//! A `FrozenClocks` exists only after the tree was configured, and it owns the CMU for as long as it lives, so a second
//! caller cannot reconfigure the tree behind a driver's back. The frequencies it reports are the ones the drivers divide
//! by -- `Hertz` is passed into `I2c0` rather than read from a register at use time -- so a wrong number fails at
//! construction, once, instead of producing a wrong baud rate on every transfer.
//!
//! ## What it does not do
//!
//! It does not start an oscillator it was not asked to start, and it does not fall back silently: a crystal that never
//! settles returns `ClockError` rather than a plausible frequency from the internal RC. It does not gate peripherals --
//! that is `emu` -- and it does not measure a clock it did not configure.
//!
//! ## The registers it touches
//!
//! `CMU_SYSCLKCTRL`, the oscillator control registers for HFXO, HFRCO, LFXO and LFRCO, and the calibration readbacks in
//! `sources.rs`; nothing outside the CMU.

mod clocks;
mod frozen;
pub mod sources;
mod types;

// Re-export public types
pub(crate) use clocks::start_hfxo;
pub use clocks::{Clocks, DEFAULT_SYSCLK_HZ};
pub use frozen::FrozenClocks;
pub use types::{ClockConfig, ClockError, Hertz, HfxoConfig, LfxoConfig};
