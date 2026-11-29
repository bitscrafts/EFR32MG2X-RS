//! An `embassy-executor` task sleeping on `Timer`, over the SYSRTC.
//!
//! ## Why this is the test that was missing
//!
//! The time driver is proven (`embassy_driver_systrc`: `schedule_wake` -> comparator -> interrupt -> waker, ten times).
//! What was missing was the **consumer**: something that uses `embassy_time::Timer` in `async` code and is woken by it.
//! The driver and the executor fail in different ways -- an executor without a driver sits there with its tasks never
//! run, a driver without an executor calls a waker nobody answers -- and proving both together would have hidden which
//! of the two broke. That is why there are two examples, and this is the second.
//!
//! ## The number that decides
//!
//! `Timer::after_millis(100)` ten times, with the time measured by `embassy-time`'s own `Instant::now()` -- that is, by
//! the clock the driver provides. If the `SYSRTC` were at 19 MHz instead of 32 768 Hz, or if the comparator armed at the
//! wrong instant, the total would come out outside 1000 ms.
//!
//! Read with `scripts/read-mailbox.sh`.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use core::sync::atomic::{AtomicU32, Ordering};

use cortex_m_rt::entry;
use embassy_efr32::Platform;
use embassy_executor::Executor;
use embassy_time::{Duration, Instant, Timer};
use panic_halt as _;
use xiao_mg24_bsp::hal::board::Board;
use xiao_mg24_bsp::hal::sysrtc::Sysrtc;

/// How many hand-overs the comparator made, to tell "it slept" from "it spun".
static WAKEUPS: AtomicU32 = AtomicU32::new(0);

/// How many waits the task performs.
const WAITS: u32 = 10;

/// The `Platform` the time driver uses.
struct SysrtcPlatform;

impl Platform for SysrtcPlatform {
    fn ticks_64() -> u64 {
        Sysrtc::now_wide_global()
    }

    fn arm(value: u32, _rearm: bool) {
        let _ = Sysrtc::schedule_at_global(value);
    }
}

embassy_efr32::time_driver!(SysrtcPlatform);

/// The comparator: acknowledges the event and hands it to the driver, which calls the waiting task's waker.
#[no_mangle]
pub extern "C" fn SYSRTC_APP_IRQHandler() {
    Sysrtc::acknowledge_compare_interrupt();
    WAKEUPS.fetch_add(1, Ordering::Relaxed);
    embassy_efr32::on_alarm::<SysrtcPlatform>();
}

/// The executor. `static mut` and an `Option` because this is a single-core board and the executor has to live for
/// ever: a `StaticCell` would do the same with one more dependency.
static mut EXECUTOR: Option<Executor> = None;

#[embassy_executor::task]
async fn sleep_and_count() {
    let start = Instant::now();
    for _ in 0..WAITS {
        Timer::after_millis(100).await;
    }
    let ms = start.elapsed().as_millis() as u32;

    let mut m = [0u8; 96];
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

    text(&mut m, &mut n, b"task: waits=");
    number(&mut m, &mut n, WAITS);
    text(&mut m, &mut n, b" ms=");
    number(&mut m, &mut n, ms);
    text(&mut m, &mut n, b" irq=");
    number(&mut m, &mut n, WAKEUPS.load(Ordering::Relaxed));

    let expected = WAITS * 100;
    let margin = expected / 20;
    let ok = ms >= expected - margin && ms <= expected + margin;
    if ok {
        mailbox::write(mailbox::Status::Pass, &m[..n]);
    } else {
        mailbox::write(mailbox::Status::Fail, &m[..n]);
    }

    // The task does not end: an executor with no tasks returns, and the example has to go on sleeping so the record can
    // be read after the program has done what it promised.
    loop {
        Timer::after(Duration::from_secs(60)).await;
    }
}

#[entry]
fn main() -> ! {
    let board = Board::take().unwrap();
    board
        .sysrtc()
        .expect("SYSRTC is handed out once")
        .unmask_interrupt();

    let executor = unsafe { (*core::ptr::addr_of_mut!(EXECUTOR)).insert(Executor::new()) };
    // `Executor::run` returns `!`: it never comes back, which is why there is no code after it. The compiler said so --
    // "unreachable statement" -- and a `loop {}` afterwards would be a false statement about what the executor does.
    executor.run(|spawner| {
        spawner.spawn(sleep_and_count()).unwrap();
    })
}
