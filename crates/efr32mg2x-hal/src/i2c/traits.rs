//! i2c: the `embedded-hal` I2C contract for `I2c0` and `I2c1`, so a sensor driver from the ecosystem runs unchanged.
//!
//! ## What this file is for
//!
//! A sensor or display driver is written against `embedded_hal::i2c::I2c`. These implementations let such a driver take an
//! `I2c0` or an `I2c1` directly, with no adapter struct in the application.
//!
//! ## Why the error type is what it is
//!
//! `Error` is the driver's own, not `Infallible`, because an I2C transfer can fail: a NACK, a bus error, an empty buffer or
//! a wait that ran out. `types.rs` maps each one to an `embedded-hal` kind.
//!
//! ## What the implementation does not do
//!
//! `transaction` runs its operations one after another as separate transfers: it issues a full `write` or `read` for each,
//! so a write followed by a read is a stop and a start, not a repeated start. A device that needs a repeated start
//! between the two must be driven through the driver's `write_read`. It does not retry, and it does not merge adjacent
//! operations of the same kind.

use super::{Error, I2c0, I2c1};
use embedded_hal::i2c::{ErrorType, I2c, Operation};

// Implement embedded-hal ErrorType for I2c0
impl ErrorType for I2c0 {
    type Error = Error;
}

// Implement embedded-hal I2C trait for I2c0
impl I2c for I2c0 {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        for operation in operations {
            match operation {
                Operation::Write(bytes) => {
                    self.write(address, bytes)?;
                }
                Operation::Read(buffer) => {
                    self.read(address, buffer)?;
                }
            }
        }
        Ok(())
    }
}

// Implement embedded-hal ErrorType for I2c1
impl ErrorType for I2c1 {
    type Error = Error;
}

// Implement embedded-hal I2C trait for I2c1
impl I2c for I2c1 {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        for operation in operations {
            match operation {
                Operation::Write(bytes) => {
                    self.write(address, bytes)?;
                }
                Operation::Read(buffer) => {
                    self.read(address, buffer)?;
                }
            }
        }
        Ok(())
    }
}
