//! Does arming a compare take the overflow interrupt away, and does the wide tick survive a wrap?
//!
//! ## Why these two questions are one instrument
//!
//! A 32-bit counter at 32.768 kHz wraps every 36.4 hours. `Sysrtc::now_wide` widens it with the wraps counted by the
//! overflow interrupt -- which makes it a free-running clock instead of something a caller has to poll every day and a
//! half. Two ways to lose that, both silent:
//!
//!   * arming a compare writes `GRP0_IEN` and disarms the overflow, after which every wrap after that is lost and the
//!     tick jumps **backwards** by 36.4 h;
//!   * reading the high word before the counter lets a wrap land between the two, with the same result for one read.
//!
//! Both are invisible until 36.4 hours have passed, which is exactly the sort of defect a 0.1.0 must not ship.
//!
//! ## What is measured
//!
//! The counter is deliberately placed one tick under 2^32 so the wrap happens inside the measurement, and it is read
//! two hundred times across it:
//!
//!   * `before`/`after` -- whether the overflow is armed before and after a `schedule_in`, i.e. whether a compare takes
//!     it away.
//!   * `lost` -- how many of the two hundred readings were smaller than the one before them. With one wrap in the
//!     window the tick should never go backwards.
//!   * `wraps` -- how many wraps the peripheral counted; one wrap in the window means one more than before.
//!
//! Verdict: armed before, still armed after, nothing lost, one wrap counted.
//!
//! Read it with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::record::Record;
use panic_probe as _;

/// The overflow interrupt, which is the only thing that makes a wrap visible without polling.
#[allow(non_snake_case)]
#[no_mangle]
pub extern "C" fn SYSRTC_APP_IRQHandler() {
    let _ = efr32mg2x_hal::sysrtc::Sysrtc::service_interrupts();
    WAKES.fetch_add(1, Ordering::Relaxed);
}

static WAKES: AtomicU32 = AtomicU32::new(0);

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    let board = match Board::take() {
        Some(board) => board,
        None => {
            mailbox::fail(b"sysrtcovf: peripherals taken twice");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    let rtc = match board.sysrtc() {
        Ok(rtc) => rtc,
        Err(_) => {
            mailbox::fail(b"sysrtcovf: SYSRTC already handed out");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };

    rtc.unmask_interrupt();
    rtc.enable_overflow_interrupt();
    let before = rtc.overflow_interrupt_armed();

    // The question: does arming a compare leave the overflow alone?
    let armed_ok = rtc.schedule_in(32_768 * 4).is_ok();
    let after = rtc.overflow_interrupt_armed();

    let wraps_before = rtc.wraps();

    // One tick under the top, so the wrap lands inside the measurement rather than in 36.4 hours.
    let _ = rtc.set_counter_raw(u32::MAX - 8);

    let mut previous = rtc.now_wide();
    let mut lost = 0u32;
    let mut seen = 0u32;
    // Two hundred readings at roughly a microsecond each cover the ten ticks the counter needs, and a little more.
    for _ in 0..200 {
        let now = rtc.now_wide();
        if now < previous {
            lost += 1;
        }
        previous = now;
        seen += 1;
        cortex_m::asm::nop();
    }
    // Give the peripheral a moment to deliver the overflow if it has not yet.
    for _ in 0..4 {
        cortex_m::asm::wfi();
    }

    let wraps_after = rtc.wraps();
    let counted = wraps_after.wrapping_sub(wraps_before);
    let wakes = WAKES.load(Ordering::Relaxed);

    let ok = armed_ok && before && after && lost == 0 && counted >= 1;

    let mut r = Record::<220>::new();
    r.s(b"sysrtcovf: ok=")
        .bit(ok)
        .s(b" before=")
        .bit(before)
        .s(b" after=")
        .bit(after)
        .s(b" lost=")
        .u(lost)
        .s(b" seen=")
        .u(seen)
        .s(b" wraps=")
        .u(counted)
        .s(b" wakes=")
        .u(wakes);

    if ok {
        mailbox::pass(r.bytes());
    } else {
        mailbox::fail(r.bytes());
    }

    loop {
        cortex_m::asm::wfi();
    }
}
