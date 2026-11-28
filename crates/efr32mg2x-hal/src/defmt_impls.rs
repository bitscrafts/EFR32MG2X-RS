//! `defmt::Format` for the error types that live in `cores/`.
//!
//! ## Why these are written by hand and not derived next to the enum
//!
//! The files in `cores/` are included by the `*-core` libraries through `#[path]`, and those libraries exist to be the
//! bench: they run the logic **on the host, with no module connected**. `defmt` is a target-side logging framework, so a
//! host crate may not depend on it -- and a `cfg_attr(feature = "defmt")` inside a shared file forces every including
//! crate to declare that feature. That was tried on 2026-11-28 and the operator rejected it for the right reason: the
//! core crates are the way to test as much as possible without the module attached, and a target dependency in one of
//! them trades that away for convenience.
//!
//! So the shared files stay free of any target attribute, and the printing lives here, in the HAL, behind the feature
//! that a product switches on.

#![cfg(feature = "defmt")]

impl defmt::Format for crate::cores::adc::AdcError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::NoSuchPin => defmt::write!(f, "cores adc: no such pin"),
            Self::NotAPort => defmt::write!(f, "cores adc: not a port"),
            Self::Differential => defmt::write!(f, "cores adc: differential"),
        }
    }
}
impl defmt::Format for crate::cores::timer::TimerError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Zero => defmt::write!(f, "cores timer: zero"),
            Self::TooFast => defmt::write!(f, "cores timer: too fast"),
            Self::TooSlow => defmt::write!(f, "cores timer: too slow"),
            Self::Enabled => defmt::write!(f, "cores timer: enabled"),
        }
    }
}
impl defmt::Format for crate::cores::timer::CaptureError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Nothing => defmt::write!(f, "cores timer: nothing"),
            Self::Ambiguous => defmt::write!(f, "cores timer: ambiguous"),
        }
    }
}
impl defmt::Format for crate::cores::spi::SlaveError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Overrun => defmt::write!(f, "cores spi: overrun"),
        }
    }
}
impl defmt::Format for crate::cores::spi::DividerError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Zero => defmt::write!(f, "cores spi: zero"),
            Self::TooFast => defmt::write!(f, "cores spi: too fast"),
            Self::TooSlow => defmt::write!(f, "cores spi: too slow"),
        }
    }
}
impl defmt::Format for crate::cores::usart::DividerError {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Zero => defmt::write!(f, "cores usart: zero"),
            Self::TooFast => defmt::write!(f, "cores usart: too fast"),
            Self::TooSlow => defmt::write!(f, "cores usart: too slow"),
        }
    }
}
impl defmt::Format for crate::cores::usart::RxProblem {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Overrun => defmt::write!(f, "cores usart: overrun"),
            Self::Framing => defmt::write!(f, "cores usart: framing"),
            Self::Parity => defmt::write!(f, "cores usart: parity"),
        }
    }
}
impl defmt::Format for crate::cores::i2c::Error {
    fn format(&self, f: defmt::Formatter) {
        match self {
            Self::Nack => defmt::write!(f, "cores i2c: nack"),
            Self::Bus => defmt::write!(f, "cores i2c: bus"),
            Self::InvalidData => defmt::write!(f, "cores i2c: invalid data"),
            Self::Timeout => defmt::write!(f, "cores i2c: timeout"),
        }
    }
}
