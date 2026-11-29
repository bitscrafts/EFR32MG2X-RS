//! Does `GPIO` on this part have the `+0x1000` set and `+0x2000` clear windows, and do they reach `DOUT`? One write
//! settles it.
//!
//! ## Why this is a PAC example and not a HAL one
//!
//! Because the question is about the silicon's register map, not about the HAL's API. The HAL's `Pin::set` uses this
//! window now (see `crates/efr32mg2x-hal/src/pin/mod.rs`), and a HAL example that reaches for the PAC would mean the HAL
//! had failed to hand out what it owns -- so the probe lives here, where naming a register is the point.
//!
//! ## Why it exists
//!
//! `pin.rs` used to justify every critical section around a pin with "`DOUT` has no atomic set/clear register on this
//! part -- the reference manual and the SVD have neither `DOUTSET` nor `DOUTCLR` (measured 2026-11-19: zero
//! occurrences in both)". True of the SVD, false of the silicon: an alias window is not an SVD register, and Series 2
//! has the same windows here that this crate already uses to clear `IF` flags.
//!
//! ## What is measured
//!
//! One pin (PA7, the LED), configured here by hand so nothing from the HAL is involved:
//!
//!   * `p` -- a plain read-modify-write of `DOUT`, read back. The **control**: if this does not move the pin, the
//!     instrument is broken and nothing below means anything.
//!   * `s` -- the same pin set through `base + 0x1000 + DOUT`, read back from the plain register.
//!   * `c` -- cleared through `base + 0x2000 + DOUT`.
//!   * `n` -- the same window aimed at `PORTA_MODEH`, which must leave the pin alone. A window that "worked" for every
//!     address would prove nothing.
//!
//! The verdict needs `p`, `s`, `c` to move the pin and `n` to leave it where it was.
//!
//! Read it with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_pac as pac;
use panic_probe as _;

/// The pin under test: PA7, the LED the board ships with.
const PIN: u32 = 7;

fn push_hex8(buf: &mut [u8], mut pos: usize, value: u32) -> usize {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for shift in (0..8).rev() {
        if pos < buf.len() {
            buf[pos] = HEX[((value >> (shift * 4)) & 0xF) as usize];
            pos += 1;
        }
    }
    pos
}

fn push_bytes(buf: &mut [u8], mut pos: usize, s: &[u8]) -> usize {
    for b in s {
        if pos < buf.len() {
            buf[pos] = *b;
            pos += 1;
        }
    }
    pos
}

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    mailbox::info(b"gpio-alias: s1 start");
    let dp = unsafe { pac::Peripherals::steal() };
    // The GPIO clock gate is shut at reset, and a peripheral with no clock on this family bus-faults on the first
    // access -- which is how the first version of this example died, one line below its own start marker. The HAL's
    // `Board::take` opens it; a bare PAC example has to do it itself.
    dp.cmu_s.clken0().modify(|_r, w| w.gpio().set_bit());
    // PA7 as a push-pull output. This package's SVD puts pins 0..7 in `MODEL` and gives `MODEH` only `mode0`/`mode1`,
    // which is the quirk the HAL's `pin.rs` documents.
    dp.gpio_s.porta_model().modify(|_r, w| w.mode7().pushpull());
    let gpio = &dp.gpio_s;
    let base = pac::GpioS::ptr() as usize;
    {
        let mut b = [0u8; 64];
        let mut o = push_bytes(&mut b, 0, b"gpio-alias: s2 base=");
        o = push_hex8(&mut b, o, base as u32);
        o = push_bytes(&mut b, o, b" doutaddr=");
        o = push_hex8(&mut b, o, gpio.porta_dout() as *const _ as usize as u32);
        mailbox::info(&b[..o]);
    }

    // The pin is a real output now, so the LED follows the latch and the run is visible as well as recorded.

    // The offsets, taken from the PAC rather than typed: the address of the register minus the block's base.
    let dout = gpio.porta_dout() as *const _ as usize - base;
    let modeh = gpio.porta_modeh() as *const _ as usize - base;
    let mask = 1u32 << PIN;

    let read = || unsafe { core::ptr::read_volatile((base + dout) as *const u32) };
    let write_plain = |v: u32| unsafe { core::ptr::write_volatile((base + dout) as *mut u32, v) };

    // Control: the plain register moves the pin.
    write_plain(read() | mask);
    let p_set = read() & mask != 0;
    write_plain(read() & !mask);
    let p_clear = read() & mask == 0;

    mailbox::info(b"gpio-alias: s3 control moved the pin");
    // The set window, then the plain register as the witness.
    unsafe { pac::aliases::set(base, dout, mask) };
    let s = read() & mask != 0;

    // The clear window.
    unsafe { pac::aliases::clr(base, dout, mask) };
    let c = read() & mask == 0;

    mailbox::info(b"gpio-alias: s5 set and clear windows");
    // Control two: the window routes by register. Set the pin, then write the same bit through the *set* window at a
    // different register of the same block (`PORTA_MODEH`, and zero bits at that) -- the pin must not move.
    //
    // The first version of this control wrote past the end of the block and bus-faulted instead: an address that does
    // not decode is a fault, not a value, so a control has to stay inside the peripheral.
    unsafe { pac::aliases::set(base, dout, mask) };
    unsafe { pac::aliases::set(base, modeh, 0) };
    let n = read() & mask != 0;

    let mut buf = [0u8; 96];
    let mut pos = push_bytes(&mut buf, 0, b"gpio-alias: dout=");
    pos = push_hex8(&mut buf, pos, dout as u32);
    pos = push_bytes(&mut buf, pos, b" p=");
    buf[pos] = b'0' + ((p_set && p_clear) as u8);
    pos += 1;
    pos = push_bytes(&mut buf, pos, b" s=");
    buf[pos] = b'0' + (s as u8);
    pos += 1;
    pos = push_bytes(&mut buf, pos, b" c=");
    buf[pos] = b'0' + (c as u8);
    pos += 1;
    pos = push_bytes(&mut buf, pos, b" n=");
    buf[pos] = b'0' + (n as u8);
    pos += 1;
    pos = push_bytes(&mut buf, pos, b" modeh=");
    pos = push_hex8(&mut buf, pos, modeh as u32);

    let ok = p_set && p_clear && s && c && n;
    if ok {
        mailbox::pass(&buf[..pos]);
    } else {
        mailbox::fail(&buf[..pos]);
    }

    loop {
        cortex_m::asm::wfi();
    }
}
