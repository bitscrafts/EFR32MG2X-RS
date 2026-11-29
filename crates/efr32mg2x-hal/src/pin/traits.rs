//! pin: the `embedded-hal` digital contracts, and why this module meets them.
//!
//! ## What this file is for
//!
//! A driver from the ecosystem -- a display, a keypad, a sensor with a reset line -- is written against
//! `embedded_hal::digital::{InputPin, OutputPin, StatefulOutputPin}`. Without these implementations, using such a driver
//! with this crate needs an adapter struct in the application, and an adapter per driver is exactly the tax a HAL exists
//! to remove.
//!
//! ## Why the error type is what it is
//!
//! `Infallible`: a GPIO write on this part cannot fail -- the pad, the mode and the drive strength were settled when the
//! pin was created -- and saying so lets callers use the blanket implementations the ecosystem provides for infallible
//! pins.
//!
//! ## What the implementation does not do
//!
//! `set_high` and `set_low` act on the pin's *logical* level, so an `active_low` pin configured by the board is driven
//! low by `set_high`. That is what the board asked for when it declared the pin inverted; a driver that needs physical
//! levels should take the pin without the inversion. Nothing here waits: the register write is the whole operation.

use super::types::{Input, Output};

impl embedded_hal::digital::ErrorType for Input<'_> {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::InputPin for Input<'_> {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_high(self))
    }

    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_low(self))
    }
}

impl embedded_hal::digital::ErrorType for Output<'_> {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::OutputPin for Output<'_> {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Output::set(self, false);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Self::Error> {
        Output::set(self, true);
        Ok(())
    }
}

impl embedded_hal::digital::StatefulOutputPin for Output<'_> {
    fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Output::is_high(self))
    }

    fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        Ok(!Output::is_high(self))
    }
}
