//! rtc: the clock source, the counter unit and the failures of the real-time clock (SYSRTC0).
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Error`, `ClockSource` and the `Seconds` alias. They are choices and a unit, with no register access.
//!
//! ## What the types mean
//!
//! `ClockSource` is `Lfxo` or `Lfrco`. `Seconds` is a plain `u32`, and the file says calendar handling belongs to the application. `Error` is `Overflow`, `Locked` and `Timeout`, and prints as `rtc: overflow`, `rtc: locked` and `rtc: timeout`.
//!
//! ## What a caller may assume
//!
//! Nothing here makes a time a date: a `Seconds` is a count and carries no epoch.

/// RTC Error Types
///
/// Errors that can occur during RTC operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error {
    /// Counter value would overflow
    Overflow,

    /// RTC registers are locked
    Locked,

    /// Timeout waiting for synchronization
    Timeout,
}

/// RTC Clock Source
///
/// Selects the clock source for the RTC counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSource {
    /// Low Frequency Crystal Oscillator (32.768 kHz typical)
    Lfxo,

    /// Low Frequency RC Oscillator (~32 kHz, less accurate)
    Lfrco,
}

/// RTC Time in seconds
///
/// Represents time as a simple seconds counter.
/// For more complex time/date handling, use external crates or implement
/// conversion functions in your application.
pub type Seconds = u32;

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Overflow => "rtc: overflow",
            Self::Locked => "rtc: locked",
            Self::Timeout => "rtc: timeout",
        })
    }
}
