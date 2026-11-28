//! A write that cannot be synchronised must be refused, not attempted.
//!
//! ## Why this exists
//!
//! Every register of the SYSRTC crosses from the counter's clock domain into the bus's, and `SYNCBUSY` is how the
//! peripheral says a transfer is still in flight. The module waited for it with a bound, and then -- after the bound
//! ran out -- **did the write anyway**, into a register that had not finished synchronising. A lost write is
//! indistinguishable from a working one until the deadline does not arrive, and by then the code that armed it is
//! long gone.
//!
//! The wait now returns a result and the write is skipped, and `try_schedule_at` takes the budget as an argument. A
//! budget of zero makes the refusal reachable on a bench instead of in a fault report.
//!
//! ## What is measured
//!
//! The counter is written, which leaves `SYNCBUSY` set for a couple of LFRCO cycles (about 30 us, thousands of
//! instructions). While it is set:
//!
//!   * `refused` -- `try_schedule_at(deadline, 0)` returns `Err`.
//!   * `nowrite` -- the compare register still holds its previous value: the refused operation did not half-happen.
//!   * `wrote` -- the same call with the default budget succeeds and the register holds the new value.
//!
//! Verdict: all three. A refusal that still wrote would be worse than no refusal at all.
//!
//! Read it with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::record::Record;
use panic_probe as _;

#[entry]
fn main() -> ! {
    mailbox::invalidate();
    let board = match Board::take() {
        Some(board) => board,
        None => {
            mailbox::fail(b"sysrtcsync: peripherals taken twice");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    let rtc = match board.sysrtc() {
        Ok(rtc) => rtc,
        Err(_) => {
            mailbox::fail(b"sysrtcsync: SYSRTC already handed out");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    // No `unmask_interrupt`: this instrument never waits for an event, and an unmasked vector with no handler installed
    // is a default handler that traps the core -- which is how the first version of this file hung.

    // A first, honest arming, so that "the register still holds its previous value" has a previous value to hold.
    let first = 1_000u32;
    let armed = rtc.try_schedule_at(first, 200_000).is_ok();
    let before = rtc.compare_value();

    // Write the counter and catch the synchronisation window: `SYNCBUSY` is set for about 30 us, which is thousands of
    // instructions, so this is a window that can be entered deliberately rather than by luck.
    let _ = rtc.set_counter_raw(0);
    let busy_after_write = rtc.is_syncing();
    let mut entered = false;
    let mut polls = 0u32;
    for _ in 0..64 {
        polls += 1;
        if rtc.is_syncing() {
            entered = true;
            break;
        }
    }
    let busy_before_call = rtc.is_syncing();

    // The question: with no budget at all, does the write happen?
    let second = 2_000u32;
    let refused = rtc.try_schedule_at(second, 0).is_err();
    let after_refusal = rtc.compare_value();
    let nowrite = after_refusal == before;

    // And the same call with the budget it normally gets must still work, or the instrument has only proved that the
    // function can say no.
    let _ = rtc.set_counter_raw(0);
    let accepted = rtc.try_schedule_at(second, 200_000).is_ok();
    let wrote = rtc.compare_value() == second;

    let ok = armed && entered && refused && nowrite && accepted && wrote;

    let mut r = Record::<240>::new();
    r.s(b"sysrtcsync: ok=")
        .bit(ok)
        .s(b" armed=")
        .bit(armed)
        .s(b" window=")
        .bit(entered)
        .s(b" refused=")
        .bit(refused)
        .s(b" nowrite=")
        .bit(nowrite)
        .s(b" accepted=")
        .bit(accepted)
        .s(b" wrote=")
        .bit(wrote)
        .s(b" before=")
        .u(before)
        .s(b" after=")
        .u(after_refusal)
        .s(b" w1=")
        .bit(busy_after_write)
        .s(b" w2=")
        .bit(busy_before_call)
        .s(b" polls=")
        .u(polls);

    if ok {
        mailbox::pass(r.bytes());
    } else {
        mailbox::fail(r.bytes());
    }

    loop {
        cortex_m::asm::wfi();
    }
}
