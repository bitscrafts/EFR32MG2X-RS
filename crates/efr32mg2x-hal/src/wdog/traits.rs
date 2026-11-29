//! wdog: the place where a watchdog contract will be implemented, and the reason nothing is here yet.
//!
//! ## What this file is for
//!
//! This file is reserved for the `embedded-hal` implementations of `wdog`. It holds none today, and it is kept so that the
//! day a standard contract exists, the implementation has an obvious home and a caller finds it where every other module
//! keeps its own.
//!
//! ## Why the error type is what it is
//!
//! There is no error type here, because there is no implementation to give one to. `embedded-hal` 1.0 has no watchdog trait.
//!
//! ## What the implementation does not do
//!
//! It does not exist, and the module does not pretend otherwise: a caller that needs a watchdog contract uses the driver's own methods
//! in the parent module, which are the supported way. The sketch of a future `feed` and `start` that used to sit here was hypothetical code in a comment and has gone; the driver's `feed` is the real one, and nothing implements it for the caller.


