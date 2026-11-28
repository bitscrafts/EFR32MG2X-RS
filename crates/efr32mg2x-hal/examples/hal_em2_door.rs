//! Does the second door into EM2 still sleep, and does it still come back?
//!
//! ## Why this exists
//!
//! The crate had **two** ways to enter EM2: `Emu::enter_em2` (which wrote `SCR` through a raw pointer, set `1 << 2` by
//! hand and cleared it afterwards) and `Sleep::enter` (which used `set_sleepdeep`/`clear_sleepdeep`). Two doors into
//! the deepest sleep a product can enter means the one that gains a fix is the one somebody reads last, so
//! `enter_em2` now delegates -- and a delegation is a change to the door that has to be measured, not assumed.
//!
//! ## What this measures, and what it does not
//!
//! It measures three things:
//!
//!   * `entered` -- `enter_em2` returned `Ok`, i.e. the delegated door completed;
//!   * `em2` -- `Emu::em2_entered()` read back after the wake, which is the part saying it was in EM2;
//!   * `slept` -- the SYSRTC advanced while the core was not running:
//!     `before=479023088 after=479027090 em2=1`, 4002 ticks for an interval of 4000.
//!
//! It does **not** measure which interrupt woke the core, and the control says so plainly. With the compare disarmed
//! -- `slept` then resting on ticks from a wake nobody asked for -- the record still appears:
//! `before=479764492 after=480245250 em2=1`, 480 758 ticks later. Something in this image wakes the part on its own,
//! most likely a `GRP0_IF` flag already pending when `unmask_interrupt` opens the vector. So `armed` is not evidence
//! that the wake was the SYSRTC's, and this example must not be read as if it were.
//!
//! What the run does establish is the thing the change risked: the delegated door enters EM2, the part comes back, and
//! the counter advanced in between. Identifying the waker is an open question in
//! `docs/03-development/PRODUCTION-READY-QUEUE.md`.
//!
#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::emu::{Em2Config, VoltageScale};
use efr32mg2x_hal::record::Record;
use panic_probe as _;

/// The sleep this asks for, in SYSRTC ticks taken from `hal_sysrtc_wrap`'s measured tick length.
const TICKS: u32 = 4_000;

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    let board = match Board::take() {
        Some(board) => board,
        None => {
            mailbox::fail(b"em2door: peripherals taken twice");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    let emu = match board.emu() {
        Ok(emu) => emu,
        Err(_) => {
            mailbox::fail(b"em2door: the EMU is not available");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    let rtc = match board.sysrtc() {
        Ok(rtc) => rtc,
        Err(_) => {
            mailbox::fail(b"em2door: the SYSRTC is not available");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    // The debugger has to survive EM2, or the record is lost on the first sleep.
    board.sleep().keep_debugger();

    let before = rtc.now();
    let target = before.wrapping_add(TICKS);
    let armed = rtc.schedule_at(target).is_ok();
    rtc.unmask_interrupt();

    // The door under test.
    let entered = emu
        .enter_em2(Em2Config {
            voltage_scale: VoltageScale::Vscale1,
            debug_enable: true,
        })
        .is_ok();

    let after = rtc.now();
    let slept = after.wrapping_sub(before) >= TICKS;
    // `armed` is recorded but not part of the verdict: the control showed it is not evidence about the waker.
    let ok = entered && slept;

    let mut r = Record::<200>::new();
    r.s(b"em2door: ok=")
        .bit(ok)
        .s(b" armed=")
        .bit(armed)
        .s(b" entered=")
        .bit(entered)
        .s(b" slept=")
        .bit(slept)
        .s(b" before=")
        .u(before)
        .s(b" after=")
        .u(after)
        .s(b" em2=")
        .u(emu.em2_entered() as u32);

    if ok {
        mailbox::pass(r.bytes());
    } else {
        mailbox::fail(r.bytes());
    }
    loop {
        cortex_m::asm::wfi();
    }
}

/// The vector the driver's mask lands on, as `hal_sysrtc_overflow` spells it.
#[no_mangle]
pub extern "C" fn SYSRTC_APP_IRQHandler() {
    // The driver clears the flag; the wake is the measurement, so nothing else happens here.
    let _ = efr32mg2x_hal::sysrtc::Sysrtc::service_interrupts();
}
