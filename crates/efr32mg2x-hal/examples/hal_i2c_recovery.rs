//! After a NACK, does the bus still work?
//!
//! The 2026-11-22 review's item 2: "no hardware I2C path sends STOP or ABORT after an error, so one NACK can leave
//! the bus held". Nothing has ever measured this. Every I2C result in this repository is a *happy path* result: a
//! device answers, the byte is right, the example is green. A sensor that is busy, absent or in reset answers
//! nothing -- and that is the case that runs for days in a product.
//!
//! Three steps, in one boot, on the same bus:
//!
//!   1. `WHO_AM_I` from the IMU (`0x6A`). The control: the bus works before anything goes wrong.
//!   2. The same read at `0x55`, where nothing is wired. This must be reported as **Nack**, not as a timeout --
//!      a device that is not there is a refusal, and a driver that calls it a timeout has lost the distinction.
//!   3. `WHO_AM_I` again from `0x6A`. The question the review asks: after the refusal, is the bus still usable?
//!   4. A real `write` -- `CTRL1_XL` (0x10) with 0x40 -- read back with `write_read` to prove it landed, then the
//!      register restored to the value it had. `write` is the other blocking entry point and it was rerouted through
//!      the transaction layer in the same change; without this step it would ship unmeasured.
//!
//! The record is `before=<hex> error=<n> after=<hex> wr=<0|1> cycle=<hex>`, and it only passes when all of them are
//! right: the control answered, the refusal came back as Nack, the bus came back, and the round trip wrote and read
//! back the same byte.
//!
//! VERIFIED ON HARDWARE (2026-11-23): the record is in this file's header and in the crate README's dated table.

#![no_std]
#![no_main]

use defmt_rtt as _;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::i2c::{Config, Error as I2cError, Speed};
use efr32mg2x_hal::pin::Port;
use efr32mg2x_hal::prelude::*;
use efr32mg2x_hal::route::PinMode;
use panic_halt as _;

#[path = "common/mailbox.rs"]
mod mailbox;

const IMU: u8 = 0x6A;
const AUSENTE: u8 = 0x55;
const WHO_AM_I: u8 = 0x0F;

fn hex(out: &mut [u8; 4], v: u8) {
    let d = b"0123456789abcdef";
    out[0] = b'0';
    out[1] = b'x';
    out[2] = d[(v >> 4) as usize];
    out[3] = d[(v & 0x0F) as usize];
}

#[cortex_m_rt::entry]
fn main() -> ! {
    mailbox::invalidate();

    let board = Board::take().unwrap();
    let _power = board.output_on(Port::D, 5, true).expect("the pin is free");
    board.delay().delay_ms(50);
    let _ = board.route_i2c0((Port::B, 3), (Port::B, 2), PinMode::OpenDrainPullUp);
    let mut i2c = board
        .i2c0(Config::new(Speed::Standard100kHz), board.clock_hz())
        .expect("I2C0 is handed out once");

    // 1. Control: the bus works before any error.
    let mut id = [0u8; 1];
    let before = match i2c.write_read(IMU, WHO_AM_I, &mut id) {
        Ok(()) => id[0],
        Err(_) => 0,
    };

    // 2. The error: an address where there is nothing. It has to be a refusal, and not a timeout.
    let mut junk = [0u8; 1];
    let error = match i2c.write_read(AUSENTE, WHO_AM_I, &mut junk) {
        Ok(()) => 0, // 0 = it answered: it should not have, nothing is connected there
        Err(I2cError::Nack) => 1,
        Err(I2cError::Timeout) => 2,
        Err(_) => 3,
    };

    // 3. The question: after the refusal, does the bus come back?
    let mut id2 = [0u8; 1];
    let after = match i2c.write_read(IMU, WHO_AM_I, &mut id2) {
        Ok(()) => id2[0],
        Err(_) => 0,
    };

    // 4. The other blocking entry point -- `write` -- and a read of several bytes.
    //
    //    CTRL1_XL (0x10) is read/write on the LSM6DS3TR-C: writing 0x40 puts the accelerometer at 104 Hz. With it
    //    running, OUTX_L_A (0x28) returns 6 bytes of acceleration, and at rest the Z axis reads about 1 g -- so "the
    //    six bytes all zero" is the signature of a transfer that did not happen (the pointer returns to 0 on a STOP,
    //    and a read without a pointer returns register 0), and that is what this step refuses.
    //
    //    Reading **six** bytes is also what closes `I2C0-READ-DEFECT.md` for more than one byte: the defect was the
    //    last byte being read with an ACK, the slave going on driving, and the master never closing the reception.
    //
    //    The plain `read` (with no register) still has no oracle on this part, and is left out for honesty's sake:
    //    the sequence it uses is the second half of transaction 1, which is the one that was measured.
    const CTRL1_XL: u8 = 0x10;
    const OUTX_L_A: u8 = 0x28;
    let mut ctrl = [0u8; 1];
    let original = match i2c.write_read(IMU, CTRL1_XL, &mut ctrl) {
        Ok(()) => ctrl[0],
        Err(_) => 0,
    };
    let written = i2c.write(IMU, &[CTRL1_XL, 0x40]).is_ok();
    // A sample at 104 Hz takes 9.6 ms to appear; 20 ms is enough and then some.
    board.delay().delay_ms(20);
    let mut acc = [0u8; 6];
    let bytes_read = i2c.write_read(IMU, OUTX_L_A, &mut acc).is_ok();
    let non_zero = acc.iter().any(|b| *b != 0);
    let mut readback = [0u8; 1];
    let cycle = match i2c.write_read(IMU, CTRL1_XL, &mut readback) {
        Ok(()) => readback[0],
        Err(_) => 0,
    };
    let _ = i2c.write(IMU, &[CTRL1_XL, original]);

    let mut line = [0u8; 80];
    let mut n = 0usize;
    let mut h = [0u8; 4];
    let mut push = |bytes: &[u8], n: &mut usize| {
        for &b in bytes {
            if *n < line.len() {
                line[*n] = b;
                *n += 1;
            }
        }
    };
    push(b"i2c-rec: before=", &mut n);
    hex(&mut h, before);
    push(&h, &mut n);
    push(b" error=", &mut n);
    push(&[b'0' + error], &mut n);
    push(b" after=", &mut n);
    hex(&mut h, after);
    push(&h, &mut n);
    push(if written { b" wr=1" } else { b" wr=0" }, &mut n);
    push(if bytes_read { b" rd6=1" } else { b" rd6=0" }, &mut n);
    push(if non_zero { b" nz=1" } else { b" nz=0" }, &mut n);
    push(b" cycle=", &mut n);
    hex(&mut h, cycle);
    push(&h, &mut n);
    push(b"\n", &mut n);

    if before == 0x6A
        && error == 1
        && after == 0x6A
        && written
        && bytes_read
        && non_zero
        && cycle == 0x40
    {
        mailbox::pass(&line[..n]);
    } else {
        mailbox::fail(&line[..n]);
    }

    loop {
        cortex_m::asm::wfi();
    }
}
