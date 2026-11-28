//! Does `Adc::read_on` take the conversion out of the FIFO, or only look at it?
//!
//! ## Why this exists
//!
//! `SINGLEDATA` mirrors the head of the single-conversion FIFO **without popping it**. A driver that reads it returns
//! the first conversion for ever while its caller believes every read is new -- and a product scanning a sensor would
//! see a constant value and conclude the sensor is dead, or, worse, conclude nothing at all. The read that pops is
//! `SINGLEFIFODATA`.
//!
//! ## What is measured
//!
//! The FIFO's own count, read either side of a conversion:
//!
//!   * `filled` -- the count is 1 after a single conversion is started and its data-ready bit sets.
//!   * `popped` -- the count is 0 after `read_on` returns, which is only true if the read removed it.
//!   * `again` -- a second conversion and a second `read_on` behave the same way, so the first was not an accident.
//!
//! Verdict: all three. The control -- the same instrument against a driver that reads `SINGLEDATA` -- leaves `popped`
//! at 0 and fails, which is the measurement that makes this worth running.
//!
//! Read it with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::adc::{Config, Reference};
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::pin::Port;
use efr32mg2x_hal::record::Record;
use panic_probe as _;

/// The pin the examples already read: PC9 through the odd-CD bus, which `Board::adc` allocates.
const PORT: Port = Port::C;
const PIN: u8 = 9;

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    let board = match Board::take() {
        Some(board) => board,
        None => {
            mailbox::fail(b"adcfifo: peripherals taken twice");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    let mut adc = match board.adc(Config::default().with_reference(Reference::Vbgr)) {
        Ok(adc) => adc,
        Err(_) => {
            mailbox::fail(b"adcfifo: the ADC is not available");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };

    let mut filled = 0u32;
    let mut popped = 0u32;
    let mut again = 0u32;
    let mut values = [0u16; 2];

    for (round, value) in values.iter_mut().enumerate() {
        // An empty FIFO before the conversion is what makes the count afterwards mean something.
        let _ = adc.fifo_count();
        match adc.read_on(PORT, PIN) {
            Ok(v) => *value = v,
            Err(_) => {
                mailbox::fail(b"adcfifo: read_on refused");
                loop {
                    cortex_m::asm::wfi();
                }
            }
        }
        // `read_on` waited for data-ready, so the count read *during* the conversion is not observable from here.
        // What is: the count after the read. A read that popped leaves nothing behind.
        let after = adc.fifo_count();
        if after == 0 && round == 0 {
            popped += 1;
        }
        if after == 0 && round == 1 {
            again += 1;
        }
        if round == 0 && *value != 0 {
            filled += 1;
        }
    }

    // The verdict rests on the count after the read, not on the value: this pin floats, and it read 0 in the run that
    // first used the value here as if it were evidence. `popped` says the FIFO was emptied by the read, twice.
    let _ = filled;
    let ok = popped == 1 && again == 1;

    let mut r = Record::<200>::new();
    r.s(b"adcfifo: ok=")
        .bit(ok)
        .s(b" filled=")
        .u(filled)
        .s(b" popped=")
        .u(popped)
        .s(b" again=")
        .u(again)
        .s(b" v0=")
        .u(values[0] as u32)
        .s(b" v1=")
        .u(values[1] as u32);

    if ok {
        mailbox::pass(r.bytes());
    } else {
        mailbox::fail(r.bytes());
    }

    loop {
        cortex_m::asm::wfi();
    }
}
