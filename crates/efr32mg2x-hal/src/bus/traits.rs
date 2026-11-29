//! The traits this module declares, on their own page: the module-shape rule in `src/README.md` gives a declared
//! public trait its own file, so that an implementor finds the contract without reading the driver.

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
