//! i2c: the configuration and the four ways a transfer can fail, kept out of the driver file.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Config`, `Speed` and `Error`, plus the conversion from the transaction layer's error and the `embedded-hal` mapping of
//! it. They are data and a mapping, with no hardware access, so they live apart from the driver that touches registers and
//! can be read -- and tested on the host -- without the peripheral.
//!
//! ## What the types mean
//!
//! `Speed` is `Standard100kHz` or `Fast400kHz`, the two rates the driver can program. `Error` is `Nack` (the device did not
//! acknowledge), `Bus` (arbitration lost or a bus timeout), `InvalidData` (an empty buffer) and `Timeout` (a handshake did
//! not complete within the driver's poll budget). `Timeout` was added because every wait used to be `while condition {}`,
//! and a device holding the bus hung the program in a loop that looked like work.
//!
//! ## What a caller may assume
//!
//! The four failures map to `embedded-hal` kinds one for one, except that `Timeout` and `InvalidData` are both
//! `ErrorKind::Other`, since `embedded-hal` has no timeout kind for I2C; the driver's own `Display` says which it was. The
//! mapping from the transaction layer is written once, here, not at each entry point.

/// I2C configuration
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// I2C bus speed
    pub speed: Speed,
}

impl Config {
    /// Create new I2C configuration with specified speed
    pub const fn new(speed: Speed) -> Self {
        Self { speed }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            speed: Speed::Standard100kHz,
        }
    }
}

/// I2C bus speed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    /// Standard mode: 100 kHz
    Standard100kHz,
    /// Fast mode: 400 kHz
    Fast400kHz,
}

/// I2C errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error {
    /// Address or data not acknowledged (NACK received)
    Nack,
    /// Bus error (arbitration lost, bus timeout, etc.)
    Bus,
    /// Invalid data (empty buffer)
    InvalidData,
    /// A hardware handshake did not complete within the driver's poll budget.
    ///
    /// Added 2026-11-17: every wait in the driver was `while condition {}`, so a device holding the bus, a missing clock
    /// or a wedged state machine hung the program in a loop that looked like work. A bus that cannot complete a
    /// transfer has to say so.
    Timeout,
}

/// The transaction layer reports the same four failures; this keeps the mapping in one place instead of a match
/// repeated at every entry point (it was written out three times before, and a fourth entry point would have made it
/// four).
impl From<crate::cores::i2c::Error> for Error {
    fn from(e: crate::cores::i2c::Error) -> Self {
        match e {
            crate::cores::i2c::Error::Nack => Error::Nack,
            crate::cores::i2c::Error::Bus => Error::Bus,
            crate::cores::i2c::Error::InvalidData => Error::InvalidData,
            crate::cores::i2c::Error::Timeout => Error::Timeout,
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Error::Nack => write!(f, "I2C NACK received"),
            Error::Bus => write!(f, "I2C bus error"),
            Error::InvalidData => write!(f, "I2C invalid data"),
            Error::Timeout => write!(f, "I2C wait timed out"),
        }
    }
}

// Implement embedded-hal Error trait
impl embedded_hal::i2c::Error for Error {
    fn kind(&self) -> embedded_hal::i2c::ErrorKind {
        match self {
            Error::Nack => embedded_hal::i2c::ErrorKind::NoAcknowledge(
                embedded_hal::i2c::NoAcknowledgeSource::Unknown,
            ),
            Error::Bus => embedded_hal::i2c::ErrorKind::Bus,
            Error::InvalidData => embedded_hal::i2c::ErrorKind::Other,
            // `embedded-hal` has no timeout kind for I2C; `Other` is the honest bucket, and the driver's own `Display`
            // says which one it was.
            Error::Timeout => embedded_hal::i2c::ErrorKind::Other,
        }
    }
}
