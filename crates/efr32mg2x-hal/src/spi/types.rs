//! spi: the bus settings, the four modes and the failures of the SPI driver.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Config`, `Mode`, `Polarity`, `Phase`, `BitOrder` and `Error`. The driver for each instance is in `mod.rs`; these are the same for all of them.
//!
//! ## What the types mean
//!
//! `Mode0` to `Mode3` are the usual CPOL/CPHA pairs, and `Mode::polarity` and `Mode::phase` split one into its two parts. `Config::default()` is `Mode0`, most significant bit first, 1 MHz; `Config::new` takes a mode and a frequency. `Error` is `Overrun`, `FrameError`, `InvalidConfig` and `Timeout`, where `Timeout` means a handshake did not finish within the driver's poll budget.
//!
//! ## What a caller may assume
//!
//! `Error` implements the `embedded-hal` SPI error trait, so generic code sees `Overrun` and `FrameFormat`; `InvalidConfig` and `Timeout` map to `Other`.

/// SPI configuration
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// SPI mode (clock polarity and phase)
    pub mode: Mode,
    /// SPI bit order
    pub bit_order: BitOrder,
    /// SPI frequency in Hz
    pub frequency: u32,
}

impl Config {
    /// Create new SPI configuration
    ///
    /// # Arguments
    ///
    /// * `mode` - SPI mode (CPOL/CPHA)
    /// * `frequency` - SPI clock frequency in Hz
    ///
    /// # Example
    ///
    /// ```no_run
    /// let config = Config::new(Mode::Mode0, 1_000_000); // 1 MHz, Mode 0
    /// ```
    pub const fn new(mode: Mode, frequency: u32) -> Self {
        Self {
            mode,
            bit_order: BitOrder::MsbFirst,
            frequency,
        }
    }

    /// Set bit order
    pub const fn with_bit_order(mut self, bit_order: BitOrder) -> Self {
        self.bit_order = bit_order;
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Mode0,
            bit_order: BitOrder::MsbFirst,
            frequency: 1_000_000, // 1 MHz default
        }
    }
}

/// SPI mode (clock polarity and phase)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// CPOL=0, CPHA=0
    Mode0,
    /// CPOL=0, CPHA=1
    Mode1,
    /// CPOL=1, CPHA=0
    Mode2,
    /// CPOL=1, CPHA=1
    Mode3,
}

impl Mode {
    /// Get clock polarity (CPOL)
    pub const fn polarity(&self) -> Polarity {
        match self {
            Mode::Mode0 | Mode::Mode1 => Polarity::IdleLow,
            Mode::Mode2 | Mode::Mode3 => Polarity::IdleHigh,
        }
    }

    /// Get clock phase (CPHA)
    pub const fn phase(&self) -> Phase {
        match self {
            Mode::Mode0 | Mode::Mode2 => Phase::CaptureOnFirstTransition,
            Mode::Mode1 | Mode::Mode3 => Phase::CaptureOnSecondTransition,
        }
    }
}

/// SPI clock polarity (CPOL)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    /// Clock is low when idle
    IdleLow,
    /// Clock is high when idle
    IdleHigh,
}

/// SPI clock phase (CPHA)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Data captured on first clock transition
    CaptureOnFirstTransition,
    /// Data captured on second clock transition
    CaptureOnSecondTransition,
}

/// SPI bit order
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitOrder {
    /// MSB transmitted first (most common)
    MsbFirst,
    /// LSB transmitted first
    LsbFirst,
}

/// SPI errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error {
    /// Overrun error (data received before previous data was read)
    Overrun,
    /// Frame error
    FrameError,
    /// Invalid configuration
    InvalidConfig,
    /// A handshake did not complete within the driver's poll budget.
    ///
    /// Added 2026-11-17 with the `flush` fix: waiting for `TXIDLE` without a bound turns a stuck shifter into a hang.
    Timeout,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Error::Overrun => write!(f, "SPI overrun error"),
            Error::FrameError => write!(f, "SPI frame error"),
            Error::InvalidConfig => write!(f, "SPI invalid configuration"),
            Error::Timeout => write!(f, "SPI handshake timed out"),
        }
    }
}

// Implement embedded-hal Error trait
impl embedded_hal::spi::Error for Error {
    fn kind(&self) -> embedded_hal::spi::ErrorKind {
        match self {
            Error::Overrun => embedded_hal::spi::ErrorKind::Overrun,
            Error::FrameError => embedded_hal::spi::ErrorKind::FrameFormat,
            Error::InvalidConfig => embedded_hal::spi::ErrorKind::Other,
            Error::Timeout => embedded_hal::spi::ErrorKind::Other,
        }
    }
}
