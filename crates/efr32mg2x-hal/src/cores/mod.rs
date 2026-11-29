//! cores: pure logic, testable on the host, compiled into the HAL that owns it.
//!
//! ## What it is
//!
//! One file per driver that has logic worth testing away from the chip: `spi`, `acmp`, `adc`, `aes`, `dma`, `gpcrc`,
//! `i2c`, `slots`, `sysrtc`, `timer` and `usart`. Each is compiled twice -- once here, and once by the matching crate
//! under `libraries/`, through `#[path]` -- so the host tests keep running and there is one copy of the code.
//!
//! ## What it guarantees
//!
//! What it holds is arithmetic and state machines with no register access: the parts a driver and its host twin must
//! agree on, byte for byte. `allow(dead_code)` is on because this layer carries everything a driver *or its host twin*
//! may call, and a build that reaches half of it is a build, not a defect.
//!
//! ## What it does not do
//!
//! It does not touch the peripheral, so it proves nothing about the device; the measurement is always the instrument.
//! The sources here were written under the library crates, where the lint budget was different, so their doc comments
//! are not yet the HAL's API documentation -- that is a separate queue item, and the behaviour is guarded by the host
//! tests the library crates still run.
//!
//! ## The registers it touches
//!
//! None. That is the reason it can run on the host.

#![allow(dead_code)]

pub mod spi;
// These sources were written under the library crates, where the lint budget was different;
// documenting them as HAL API is a separate item (QUEUE backlog). The behaviour is covered by
// the host tests that the library crates still run.
pub mod acmp;
pub mod adc;
pub mod aes;
pub mod dma;
pub mod gpcrc;
pub mod i2c;
pub mod slots;
pub mod sysrtc;
pub mod timer;
pub mod usart;
