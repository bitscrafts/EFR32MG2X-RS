//! rtc: the place where a real-time-clock or alarm contract will be implemented, and the reason nothing is here yet.
//!
//! ## What this file is for
//!
//! This file is reserved for the `embedded-hal` implementations of `rtc`. It holds none today, and it is kept so that the
//! day a standard contract exists, the implementation has an obvious home and a caller finds it where every other module
//! keeps its own.
//!
//! ## Why the error type is what it is
//!
//! There is no error type here, because there is no implementation to give one to. `embedded-hal` 1.0 has no RTC trait.
//!
//! ## What the implementation does not do
//!
//! It does not exist, and the module does not pretend otherwise: a caller that needs a real-time-clock or alarm contract uses the driver's own methods
//! in the parent module, which are the supported way. The alarm and the conversions live in the parent module, against the clock source it was given.


