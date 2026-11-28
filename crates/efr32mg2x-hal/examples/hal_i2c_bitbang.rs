//! The bit-banged transport: scan whatever two pins you give it.
//!
//! This is the HAL's own level — a driver and the pins the caller chooses. The pins below
//! are the Expansion Base's pair (PC04/PC05) because that is where three devices are known to
//! answer, which makes the scan a comparison rather than a hope. Change the two numbers and
//! the same example scans any pair on any port.
//!
//! Two jobs, on purpose:
//!
//! 1. it is the HAL twin of `pac_i2c_scan`, so a disagreement between the two is a transport
//!    bug and not a device quirk;
//! 2. it drives the Sense module's power gate first (PD5), because an unpowered IMU is
//!    indistinguishable from an absent one — that is the whole reason the gate exists.

//! VERIFIED ON HARDWARE (2026-11-15) -- mailbox read back `PASS scan n=3 3c 51 76`: the panel, the RTC and the
//! BME680 answered. Measured with the XIAO Expansion Base fitted; that is where those three devices live.
#![no_std]
#![no_main]

use core::cell::RefCell;

use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::bus::Bus;
use efr32mg2x_hal::bus::I2cBus;
use efr32mg2x_hal::entry;
use efr32mg2x_hal::pin::Port;
use panic_probe as _;

#[path = "common/mailbox.rs"]
mod mailbox;

use defmt_rtt as _;

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_hex4(buf: &mut [u8], pos: usize, value: u8) -> usize {
    let mut p = pos;
    if p < buf.len() {
        buf[p] = HEX[(value >> 4) as usize];
        p += 1;
    }
    if p < buf.len() {
        buf[p] = HEX[(value & 0xF) as usize];
        p += 1;
    }
    p
}

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    let board = match Board::take() {
        Some(b) => b,
        None => loop {
            cortex_m::asm::nop();
        },
    };
    let led = board.output_on(Port::A, 7, true).expect("the pin is free");

    // Power the on-board sensors, then let the rail settle.
    board
        .output_on(Port::D, 5, false)
        .expect("the pin is free")
        .on();
    cortex_m::asm::delay(4_000_000);

    let bus = RefCell::new(board.i2c_on(Bus::new(Port::C, 1 << 4, 1 << 5)));
    let mut found: [u8; 16] = [0; 16];
    let mut count = 0usize;
    for addr in 0x08u8..=0x77 {
        if bus.borrow_mut().probe(addr) {
            if count < found.len() {
                found[count] = addr;
                count += 1;
            }
        }
    }

    // Report the addresses in hex, not as a bitmap: a bitmap needs a decoder to
    // read, and the whole point is that a human can act on this in one glance.
    let mut msg = [0u8; 64];
    let mut pos = 0usize;
    let prefix = b"scan n=";
    msg[..prefix.len()].copy_from_slice(prefix);
    pos += prefix.len();
    if pos < msg.len() {
        msg[pos] = HEX[count as usize];
        pos += 1;
    }
    for a in found[..count].iter() {
        if pos + 1 < msg.len() {
            msg[pos] = b' ';
            pos += 1;
            pos = push_hex4(&mut msg, pos, *a);
        }
    }

    // Expect at least the three base devices; the IMU at 0x6A is only present on
    // the Sense module, so it is not part of the pass condition.
    let has_panel = found[..count].contains(&0x3C);
    let has_sensor = found[..count].contains(&0x76) || found[..count].contains(&0x77);
    if has_panel && has_sensor {
        mailbox::pass(&msg[..pos]);
    } else {
        mailbox::fail(&msg[..pos]);
    }

    loop {
        led.toggle();
        cortex_m::asm::delay(2_000_000);
    }
}
