//! clock: the frequency newtype and the oscillator settings, kept out of the driver file.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Hertz`, `HfxoConfig`, `LfxoConfig`, `ClockConfig` and `ClockError`. They are plain data, so they are shared with the code that only needs a frequency and not the clock tree.
//!
//! ## What the types mean
//!
//! `Hertz` wraps a `u32` so a frequency is never confused with a count. `ClockConfig` names an optional HFXO and an optional LFXO; `LfxoConfig::default()` is 32 768 Hz. `ClockError` is `HfxoTimeout`, `LfxoTimeout` and `InvalidFrequency`.
//!
//! ## What a caller may assume
//!
//! These types only describe a request: that an oscillator settles is reported by the driver as `HfxoTimeout` or `LfxoTimeout`, not guaranteed by the configuration.

/// Clock frequencies in Hertz
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Hertz(pub u32);

impl From<u32> for Hertz {
    fn from(freq: u32) -> Self {
        Hertz(freq)
    }
}

impl From<Hertz> for u32 {
    fn from(hz: Hertz) -> u32 {
        hz.0
    }
}

/// High Frequency Crystal Oscillator (HFXO) configuration
#[derive(Copy, Clone, Debug)]
pub struct HfxoConfig {
    /// Crystal frequency in Hz (typically 38.4 MHz or 39 MHz for XIAO MG24)
    pub frequency: Hertz,
}

impl HfxoConfig {
    /// Create a new HFXO configuration with the specified frequency
    pub fn new(frequency: u32) -> Self {
        Self {
            frequency: Hertz(frequency),
        }
    }
}

/// Low Frequency Crystal Oscillator (LFXO) configuration
#[derive(Copy, Clone, Debug)]
pub struct LfxoConfig {
    /// Crystal frequency in Hz (typically 32768 Hz)
    pub frequency: Hertz,
}

impl LfxoConfig {
    /// Create a new LFXO configuration with the specified frequency
    pub fn new(frequency: u32) -> Self {
        Self {
            frequency: Hertz(frequency),
        }
    }
}

impl Default for LfxoConfig {
    fn default() -> Self {
        Self::new(32_768)
    }
}

/// Clock configuration
#[derive(Default, Copy, Clone, Debug)]
pub struct ClockConfig {
    /// High Frequency Crystal Oscillator configuration
    pub hfxo: Option<HfxoConfig>,
    /// Low Frequency Crystal Oscillator configuration
    pub lfxo: Option<LfxoConfig>,
}

/// Clock configuration errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ClockError {
    /// HFXO failed to stabilize within timeout
    HfxoTimeout,
    /// LFXO failed to stabilize within timeout
    LfxoTimeout,
    /// Invalid frequency configuration
    InvalidFrequency,
}

impl core::fmt::Display for ClockError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ClockError::HfxoTimeout => write!(f, "HFXO stabilization timeout"),
            ClockError::LfxoTimeout => write!(f, "LFXO stabilization timeout"),
            ClockError::InvalidFrequency => write!(f, "Invalid frequency configuration"),
        }
    }
}
