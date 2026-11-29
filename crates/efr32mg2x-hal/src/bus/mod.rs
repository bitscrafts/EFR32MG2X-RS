//! bus: the I2C master contract every driver is written against, and a bus two drivers can share.
//!
//! ## What it is
//!
//! `I2cBus` (in `traits.rs`), its bit-banged implementation (`bus::bitbang`), `SharedBus` and `BusError`. A display, a
//! sensor and a clock driver talk to the trait and never to a peripheral, so the transport underneath can change without
//! touching them.
//!
//! ## What it guarantees
//!
//! `SharedBus` lets one pair of wires serve several drivers: each takes a `&RefCell<B>` and borrows it per call, so
//! borrows are checked at runtime and the drivers -- which never nest them -- coexist without the borrow checker
//! forbidding the obvious program. `I2cBus` is implemented for `&mut T` as well, so a driver can take `&mut bus`
//! instead of consuming the transport.
//!
//! ## What it does not do
//!
//! It is not `embedded-hal`'s `I2c`: the register helpers `read_reg` and `read_regs` are what sensor drivers actually
//! need, and an adapter over the standard traits can be written on top in a few lines when a crate requires it. It does
//! not arbitrate, retry or pace: a NACK is reported, and the caller decides.
//!
//! The opening of this file used to say the on-chip I2C0 master could not complete a read after a write, so the
//! bit-banger was the only working transport. That defect **closed on 2026-11-23** (`docs/04-reference/I2C0-READ-DEFECT.md`:
//! `i2c-rec: «antes=0x6a erro=1 depois=0x6a wr=1 rd6=1 nz=1 volta=0x40»`, a six-byte burst with data that is not zero),
//! and `i2c` is now measured too. Both transports exist; the bit-banger remains for a pair of pins the block cannot
//! reach.
//!
//! ## The registers it touches
//!
//! None here: this file is the contract. The GPIO registers are touched by `bus::bitbang`, and the I2C block by `i2c`.

mod traits;
pub use traits::*;

pub mod bitbang;

pub use crate::pin::Port;
pub use bitbang::{BitBangI2c, Bus};

use core::cell::RefCell;

/// A bus shared between drivers.
///
/// A panel and a sensor live on the same two wires, and each driver wants to
/// own "the bus" for its own calls. Rather than make every driver take the bus
/// per call, hand them a `&RefCell<B>`: borrows are checked at runtime (and the
/// drivers never nest them), so two drivers can coexist without the borrow
/// checker forbidding the obvious program.
pub struct SharedBus<'a, B: I2cBus> {
    cell: &'a RefCell<B>,
}

impl<'a, B: I2cBus> SharedBus<'a, B> {
    /// Wrap a bus cell for handing to a driver.
    pub fn new(cell: &'a RefCell<B>) -> Self {
        Self { cell }
    }
}

impl<B: I2cBus> I2cBus for SharedBus<'_, B> {
    fn probe(&mut self, addr: u8) -> bool {
        self.cell.borrow_mut().probe(addr)
    }
    fn write(&mut self, addr: u8, bytes: &[u8]) -> Result<(), BusError> {
        self.cell.borrow_mut().write(addr, bytes)
    }
    fn read(&mut self, addr: u8, out: &mut [u8]) -> Result<(), BusError> {
        self.cell.borrow_mut().read(addr, out)
    }
    fn write_read(&mut self, addr: u8, prefix: &[u8], out: &mut [u8]) -> Result<(), BusError> {
        self.cell.borrow_mut().write_read(addr, prefix, out)
    }
    fn write_reg(&mut self, addr: u8, reg: u8, value: u8) -> Result<(), BusError> {
        self.cell.borrow_mut().write_reg(addr, reg, value)
    }
    fn read_reg(&mut self, addr: u8, reg: u8) -> Result<u8, BusError> {
        self.cell.borrow_mut().read_reg(addr, reg)
    }
    fn read_regs(&mut self, addr: u8, reg: u8, out: &mut [u8]) -> Result<(), BusError> {
        self.cell.borrow_mut().read_regs(addr, reg, out)
    }
}

/// Errors a bus implementation can report.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum BusError {
    /// The device did not acknowledge its address.
    NoAck,
    /// The device acknowledged the address but not a data byte.
    DataNack,
    /// The bus did not respond in the expected way (start/stop conditions,
    /// arbitration, timeouts).
    Bus,
    /// The implementation cannot do this operation at all, so a driver fails
    /// loudly instead of returning invented bytes.
    ///
    /// No implementation in this crate returns it today: it was written for the
    /// I2C0 backend while that block's read path was broken, and that defect
    /// closed on 2026-11-23 (`docs/04-reference/I2C0-READ-DEFECT.md`). It stays
    /// because a transport that cannot do an operation is a state a future one
    /// may be in, and naming it is cheaper than inventing bytes.
    Unsupported,
}

/// Let a driver take `&mut bus` instead of consuming the bus, so one transport
/// can serve a panel and a sensor in the same loop.
impl<T: I2cBus + ?Sized> I2cBus for &mut T {
    fn probe(&mut self, addr: u8) -> bool {
        (**self).probe(addr)
    }
    fn write(&mut self, addr: u8, bytes: &[u8]) -> Result<(), BusError> {
        (**self).write(addr, bytes)
    }
    fn read(&mut self, addr: u8, out: &mut [u8]) -> Result<(), BusError> {
        (**self).read(addr, out)
    }
    fn write_read(&mut self, addr: u8, prefix: &[u8], out: &mut [u8]) -> Result<(), BusError> {
        (**self).write_read(addr, prefix, out)
    }
    fn write_reg(&mut self, addr: u8, reg: u8, value: u8) -> Result<(), BusError> {
        (**self).write_reg(addr, reg, value)
    }
    fn read_reg(&mut self, addr: u8, reg: u8) -> Result<u8, BusError> {
        (**self).read_reg(addr, reg)
    }
    fn read_regs(&mut self, addr: u8, reg: u8, out: &mut [u8]) -> Result<(), BusError> {
        (**self).read_regs(addr, reg, out)
    }
}
