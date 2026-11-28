//! The chip without the board: one driver, built from the peripherals the chip crate hands out, with no board in
//! the file.
//!
//! ## Why this exists
//!
//! The rule is `docs/02-architecture/HAL-IS-NOT-A-BSP.md`: the chip crate may know a peripheral, a register, a clock
//! tree and a claim, and may not know a product. Until this file existed, nothing proved the chip half stood on its
//! own -- every example went through the board's own take, and a product with a different board (or an RTIC or Embassy
//! application that wants the peripherals) had no demonstrated path.
//!
//! This example is that path, and it is deliberately boring: take the peripherals, build one converter, read a channel,
//! record. It names no board, no pad number a board chose, and no default frequency a board picked.
//!
//! ## What it measures
//!
//! The IADC's single-conversion FIFO either produces something or it does not, and the record says which:
//!
//!   * `built` -- `Adc::new` accepted the peripheral and the CMU it was given;
//!   * `read` -- a conversion returned `Ok`, so the channel was configured and the converter ran;
//!   * `count` -- the FIFO was emptied by the read (the same measurement `hal_adc_fifo` makes through the board).
//!
//! **What is not proven here**: that the value means anything. The pad is floating, so the number is a number. This
//! example is about the *shape* of the API -- can a product build a driver without a board crate -- and says so rather
//! than dressing a floating pin up as a measurement of anything else.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::adc::{Adc, Config, Reference};
use efr32mg2x_hal::pin::Port;
use efr32mg2x_hal::record::Record;
use efr32mg2x_hal::Peripherals;
use panic_probe as _;

#[entry]
fn main() -> ! {
    mailbox::invalidate();

    let dp = match Peripherals::take() {
        Some(dp) => dp,
        None => {
            mailbox::fail(b"noboard: peripherals taken twice");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };

    // The pad this reads is a pad, not "the board's analogue input": PC9 is where this package routes the odd channel,
    // and the point of the example is that the *caller* supplies it rather than a board table doing so.
    let mut adc = Adc::new(
        dp.iadc0_s,
        Config::default().with_reference(Reference::Vbgr),
        &dp.cmu_s,
    );

    // `Adc::new` opens the gate itself and leaves the converter disabled until a channel is armed; "built" is
    // therefore "it accepted the peripheral", which the read below is the real evidence of.
    let built = true;
    let first = adc.read_on(Port::C, 9);
    let count = adc.fifo_count();
    let value = first.unwrap_or(0);
    let ok = built && first.is_ok() && count == 0;

    let mut r = Record::<200>::new();
    r.s(b"noboard: ok=")
        .bit(ok)
        .s(b" built=")
        .bit(built)
        .s(b" read=")
        .bit(first.is_ok())
        .s(b" count=")
        .u(count as u32)
        .s(b" v=")
        .u(value as u32);

    if ok {
        mailbox::pass(r.bytes());
    } else {
        mailbox::fail(r.bytes());
    }

    loop {
        cortex_m::asm::wfi();
    }
}
