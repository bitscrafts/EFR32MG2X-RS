//! adc: the settings of a conversion, and what can start one.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Resolution`, `Reference`, `Channel`, `Config`, `Trigger` and `Error`. They hold no register access, so they sit apart from the driver and read without the converter.
//!
//! ## What the types mean
//!
//! `Reference` is the internal `Vbgr` bandgap or `Vdd`. `Trigger` is `Software`, where the CPU writes `CMD.SINGLESTART`, or `PrsPositiveEdge(channel)`, measured on the board: with `TRIGGER.SINGLETRIGSEL = PRSPOS` one positive edge on an asynchronous PRS channel converts once, and arming the queue alone converts nothing. `Error` is `Timeout`, `InvalidChannel` and `Triggered`.
//!
//! ## What a caller may assume
//!
//! `Config::default()` is 12 bits against `Vbgr`, and `Resolution` has the one value the driver programs. `Adc::read` always uses the software trigger; a read while the converter is armed by PRS returns `Error::Triggered`, because only a PRS edge starts a conversion there.

/// ADC resolution
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// 12-bit resolution (default)
    Bits12,
}

/// ADC reference voltage source
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    /// Internal 1.21V bandgap reference
    Vbgr,
    /// VDD supply voltage
    Vdd,
}

/// ADC input channel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Channel 0 - Port A Pin 0
    Ch0 = 0,
    /// Channel 1 - Port A Pin 1
    Ch1 = 1,
    /// Channel 2 - Port A Pin 2
    Ch2 = 2,
    /// Channel 3 - Port A Pin 3
    Ch3 = 3,
    /// Channel 4 - Port A Pin 4
    Ch4 = 4,
    /// Channel 5 - Port A Pin 5
    Ch5 = 5,
    /// Ground reference (for testing)
    Gnd = 15,
}

/// ADC configuration
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// ADC resolution
    pub resolution: Resolution,
    /// Reference voltage source
    pub reference: Reference,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            resolution: Resolution::Bits12,
            reference: Reference::Vbgr,
        }
    }
}

impl Config {
    /// Create a new ADC configuration with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the ADC resolution
    pub fn with_resolution(mut self, resolution: Resolution) -> Self {
        self.resolution = resolution;
        self
    }

    /// Set the reference voltage source
    pub fn with_reference(mut self, reference: Reference) -> Self {
        self.reference = reference;
        self
    }
}

/// ADC errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error {
    /// Conversion timeout
    Timeout,
    /// Invalid channel
    InvalidChannel,
    /// A conversion was read while the converter is armed by PRS, where only a PRS edge starts one.
    Triggered,
}

/// What starts one conversion.
///
/// The default, and what every caller of [`Adc::read`](crate::adc::Adc::read) uses, is the CPU writing
/// `CMD.SINGLESTART`. The other variant is measured on the board (2026-11-26): with `TRIGGER.SINGLETRIGSEL = PRSPOS`, one
/// positive edge on an asynchronous PRS channel converts once, and arming the queue alone converts nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The CPU writes `CMD.SINGLESTART` and gets one conversion.
    Software,
    /// A positive edge on this asynchronous PRS channel converts once.
    PrsPositiveEdge(u8),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Timeout => "adc: timeout",
            Self::InvalidChannel => "adc: invalid channel",
            Self::Triggered => "adc: triggered",
        })
    }
}
