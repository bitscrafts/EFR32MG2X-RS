//! The Embassy time driver on the SYSRTC, with a waker that counts.
//!
//! ## What this closes
//!
//! The `embassy-efr32` crate has the driver, the choice of deadline and the 64-to-32-bit conversion tested on the host,
//! and its own documentation names what was missing: *"That a comparator interrupt wakes a task on the board does
//! **not** [prove] -- it needs the board, a deadline shorter than a second and a waker that prints."* This example is
//! that test, and the waker counts instead of printing because the record has to fit where it can be read over SWD.
//!
//! ## Why there is no `embassy-executor` here
//!
//! What has to be proven is the **driver's chain**: `schedule_wake` picks the deadline, arms the comparator, the
//! interrupt fires, and the waker that was stored is called. An executor is that chain's consumer, not part of it --
//! and proving it now would also prove the executor, which is someone else's code, and would hide which of the two
//! halves failed. With a waker of its own, what fails is always the driver.
//!
//! `embassy_time_driver::now()` and `schedule_wake()` are the global functions any consumer (including `embassy-time`)
//! uses; they are what this example calls.
//!
//! ## The control
//!
//! The total is measured by the driver's own 64-bit tick and by a second, independent clock (the DWT), as in
//! `hal_sysrtc_wide`. The DWT is restarted **after** the last `wfi`: it was measured that it freezes on the first sleep
//! and does not resume.
//!
//! Read with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use core::sync::atomic::{AtomicU32, Ordering};
use core::task::{RawWaker, RawWakerVTable, Waker};

use cortex_m_rt::entry;
use embassy_efr32::Platform;
use panic_halt as _;
use xiao_mg24_bsp::hal::board::Board;
use xiao_mg24_bsp::hal::pin::Port;
use xiao_mg24_bsp::hal::sysrtc::Sysrtc;

/// How many times the waker was called.
static WAKEUPS: AtomicU32 = AtomicU32::new(0);

/// A 100 ms wait in SYSRTC ticks.
const TICKS_100MS: u64 = 3_277;

/// How many waits the example performs.
const WAITS: u32 = 10;

/// The `Platform` the driver uses: the clock comes from the HAL, and so does the comparator.
struct SysrtcPlatform;

impl Platform for SysrtcPlatform {
    fn ticks_64() -> u64 {
        // The global version of the clock, not a handle: `Platform` is a trait of static functions, called from
        // contexts that cannot own the peripheral. The HAL keeps the address when the module is taken, and the
        // widening is the same global state -- one clock, one answer.
        Sysrtc::now_wide_global()
    }

    fn arm(value: u32, _rearm: bool) {
        // `_rearm` is true when the deadline is further away than the counter's 32 bits. With 100 ms deadlines it never
        // happens; when it does, the driver calls `schedule_wake` again on the deadline it has just armed, and that
        // call is what rearms. Ignoring it here does not lose the wait -- it would be lost if this `arm` were the only
        // place anyone rearmed, and it is not.
        let _ = Sysrtc::schedule_at_global(value);
    }
}

// Installs this driver as `embassy-time-driver`'s time driver.
embassy_efr32::time_driver!(SysrtcPlatform);

// --- the waker -------------------------------------------------------------------------------

unsafe fn waker_clone(p: *const ()) -> RawWaker {
    RawWaker::new(p, &VTABLE)
}

unsafe fn waker_wake(_p: *const ()) {
    WAKEUPS.fetch_add(1, Ordering::Relaxed);
}

unsafe fn waker_wake_by_ref(_p: *const ()) {
    WAKEUPS.fetch_add(1, Ordering::Relaxed);
}

unsafe fn waker_drop(_p: *const ()) {}

static VTABLE: RawWakerVTable =
    RawWakerVTable::new(waker_clone, waker_wake, waker_wake_by_ref, waker_drop);

fn waker() -> Waker {
    // SAFETY: the vtable above honours the contract, and the waker carries no state -- the counter is static.
    unsafe { Waker::from_raw(RawWaker::new(core::ptr::null(), &VTABLE)) }
}

/// The comparator's handler: acknowledges the event and hands it to the driver.
///
/// Without the hand-over, the comparator fires and the waker is never called: the core wakes, does nothing and goes
/// back to sleep.
#[no_mangle]
pub extern "C" fn SYSRTC_APP_IRQHandler() {
    Sysrtc::acknowledge_compare_interrupt();
    embassy_efr32::on_alarm::<SysrtcPlatform>();
}

fn report(ok: bool, wakes: u32, ms: u32, wall_ms: u32) {
    let mut m = [0u8; 128];
    let mut n = 0usize;

    fn text(m: &mut [u8], n: &mut usize, s: &[u8]) {
        for b in s {
            if *n < m.len() {
                m[*n] = *b;
                *n += 1;
            }
        }
    }
    fn number(m: &mut [u8], n: &mut usize, v: u32) {
        let mut d = [0u8; 10];
        let mut k = 0usize;
        let mut v = v;
        loop {
            d[k] = b'0' + (v % 10) as u8;
            v /= 10;
            k += 1;
            if v == 0 || k == d.len() {
                break;
            }
        }
        while k > 0 {
            k -= 1;
            if *n < m.len() {
                m[*n] = d[k];
                *n += 1;
            }
        }
    }

    text(&mut m, &mut n, b"emb: wakes=");
    number(&mut m, &mut n, wakes);
    text(&mut m, &mut n, b" driver_ms=");
    number(&mut m, &mut n, ms);
    text(&mut m, &mut n, b" wall_ms=");
    number(&mut m, &mut n, wall_ms);

    if ok {
        mailbox::write(mailbox::Status::Pass, &m[..n]);
    } else {
        mailbox::write(mailbox::Status::Fail, &m[..n]);
    }
}

#[entry]
fn main() -> ! {
    // The BSP's mailbox keeps the last record; writing over it is what is wanted here.
    let board = Board::take().unwrap();
    let mut led = board.output_on(Port::A, 7, false).expect("the pin is free");

    // `board.sysrtc().expect("SYSRTC is handed out once")` also records the base in the HAL, which is what the global
    // accessors use.
    board
        .sysrtc()
        .expect("SYSRTC is handed out once")
        .unmask_interrupt();

    let hw_hz: u32 = board.clock_hz().into();
    let w = waker();

    // The driver's time is the SYSRTC's time: the `now()` here is the same count `Platform::ticks_64` returns.
    let t0 = embassy_time_driver::now();
    for _ in 0..WAITS {
        let target = embassy_time_driver::now() + TICKS_100MS;
        let before = WAKEUPS.load(Ordering::Relaxed);
        // It is this call that decides the deadline and arms the comparator -- the path this example exists to prove.
        embassy_time_driver::schedule_wake(target, &w);
        let mut spins = 0u32;
        while WAKEUPS.load(Ordering::Relaxed) == before {
            cortex_m::asm::wfi();
            spins += 1;
            if spins > 4_000_000 {
                break;
            }
        }
    }
    let ticks = (embassy_time_driver::now() - t0) as u32;
    let wakes = WAKEUPS.load(Ordering::Relaxed);

    // The independent control, measured after the sleeps: the DWT freezes on the first `wfi`, which is why the phase it
    // measures is a spinning wait, with the same deadline as the driver's.
    let _ = unsafe { xiao_mg24_bsp::hal::dwt::start() };
    let cycles0 = xiao_mg24_bsp::hal::dwt::cycles();
    let t_spin0 = embassy_time_driver::now();
    while (embassy_time_driver::now() - t_spin0) < (WAITS as u64) * TICKS_100MS {
        cortex_m::asm::nop();
    }
    let cycles = xiao_mg24_bsp::hal::dwt::cycles().wrapping_sub(cycles0);

    let driver_ms = (ticks as u64 * 1000 / 32_768) as u32;
    let wall_ms = if hw_hz == 0 {
        0
    } else {
        (cycles as u64 * 1000 / u64::from(hw_hz)) as u32
    };

    let expected = WAITS * 100;
    let margin = expected / 20;
    let close = |v: u32| v >= expected - margin && v <= expected + margin;
    let ok = wakes >= WAITS && close(driver_ms) && close(wall_ms);

    report(ok, wakes, driver_ms, wall_ms);
    led.on();

    loop {
        cortex_m::asm::wfi();
    }
}
