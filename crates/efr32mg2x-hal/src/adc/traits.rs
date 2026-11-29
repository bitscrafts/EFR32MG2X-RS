//! adc: the place where an analogue-to-digital contract will be implemented, and the reason nothing is here yet.
//!
//! ## What this file is for
//!
//! This file is reserved for the `embedded-hal` implementations of `adc`. It holds none today, and it is kept so that the
//! day a standard contract exists, the implementation has an obvious home and a caller finds it where every other module
//! keeps its own.
//!
//! ## Why the error type is what it is
//!
//! There is no error type here, because there is no implementation to give one to. `embedded-hal` 1.0 defines no ADC trait, so there is nothing to be an error of.
//!
//! ## What the implementation does not do
//!
//! It does not exist, and the module does not pretend otherwise: a caller that needs an analogue-to-digital contract uses the driver's own methods
//! in the parent module, which are the supported way. The blocking `read` in the main module is the whole API until one exists.
