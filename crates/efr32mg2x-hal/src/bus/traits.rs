//! bus: `I2cBus`, the contract a sensor driver is written against, so the transport underneath can change.
//!
//! ## What this file is for
//!
//! `I2cBus` is a 7-bit-addressed I2C master: `probe`, `write`, `read` and `write_read` are required, and `write_reg`,
//! `read_reg` and `read_regs` are provided in terms of them. A driver for a sensor takes an `impl I2cBus` and does not know
//! whether the bytes leave through the bit-banger or the I2C block.
//!
//! ## Why the error type is what it is
//!
//! Every fallible method returns `BusError`, one type for every transport, so the code above it handles a failed transfer
//! once. `probe` returns a `bool` because "nothing answered" is an expected result, not a fault.
//!
//! ## What the implementation does not do
//!
//! The trait fixes no timing and no retry. `write_read` is defined as a write, a repeated start and a read, and an
//! implementation that issues a stop between them does not satisfy it. The provided register helpers add no locking, so two
//! callers sharing a bus must be serialised by the caller.

use super::BusError;

/// A 7-bit-addressed I2C master.
pub trait I2cBus {
    /// Does anything answer at `addr`?
    fn probe(&mut self, addr: u8) -> bool;

    /// Write `bytes` to `addr` (START, address+W, data, STOP).
    fn write(&mut self, addr: u8, bytes: &[u8]) -> Result<(), BusError>;

    /// Read into `out` from `addr` (START, address+R, data, STOP).
    fn read(&mut self, addr: u8, out: &mut [u8]) -> Result<(), BusError>;

    /// Write `prefix`, repeated START, then read into `out`.
    fn write_read(&mut self, addr: u8, prefix: &[u8], out: &mut [u8]) -> Result<(), BusError>;

    /// Write one 8-bit register.
    fn write_reg(&mut self, addr: u8, reg: u8, value: u8) -> Result<(), BusError> {
        self.write(addr, &[reg, value])
    }

    /// Read one 8-bit register.
    fn read_reg(&mut self, addr: u8, reg: u8) -> Result<u8, BusError> {
        let mut b = [0u8; 1];
        self.write_read(addr, &[reg], &mut b)?;
        Ok(b[0])
    }

    /// Read a run of registers starting at `reg`.
    fn read_regs(&mut self, addr: u8, reg: u8, out: &mut [u8]) -> Result<(), BusError> {
        self.write_read(addr, &[reg], out)
    }
}
