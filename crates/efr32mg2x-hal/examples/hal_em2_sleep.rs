//! EM2: ten one-second naps, with the SYSRTC doing the waking.
//!
//! ## What this example proves
//!
//! That the core **enters** EM2 and **comes back**, and that the way back is the one that was asked for: the SYSRTC
//! wakes the core by comparison, and `take_compare_event()` says whether it was that. Without the check, a `wfi` that
//! returns immediately looks just like a one-second sleep -- the counter would report ten naps and no time would have
//! passed.
//!
//! ## How to read the result
//!
//! `defmt` over RTT, one line per wake-up. With `--release` built and the board attached to lnx:
//!
//! ```text
//! probe-rs run --chip EFR32MG24B220F1536IM48 target/thumbv8m.main-none-eabihf/release/examples/hal_em2_sleep
//! ```
//!
//! The sign of success is not the absence of an error, it is the **wall clock**: ten lines about a second apart, the
//! last one after ~10 s. The symptoms it tells apart:
//!
//! - ten lines at once -> the sleep did not happen (`SLEEPDEEP` never took, or the `wfi` returned);
//! - one line and then nothing -> it woke, it did not wake: the interrupt was not armed;
//! - no line at all, dead RTT -> it entered EM2 and the debugger went with it (`keep_debugger` missing).

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::pin::Port;
use panic_halt as _;

use defmt_rtt as _;

/// How many times the SYSRTC comparator woke the core.
///
/// The handler writes here because `main` is inside the `wfi` when it happens: there is no way to lend it the `Sysrtc`,
/// and without a shared place to count, the example could not tell "it woke ten times" from "it woke once and got
/// stuck".
static WAKEUPS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// The handler that was missing.
///
/// The first version of this example unmasked the `NVIC` without registering any handler, and the HAL itself warns
/// about exactly that: "unmasking before a handler exists sends the first event to the weak default handler, which
/// loops forever". Measured on the board: one line of RTT and then silence -- the core woke, entered `DefaultHandler`
/// and never came back. It is the second symptom on the list written before the test, and it is the one that happened.
///
/// The strong symbol that replaces the default.
///
/// The PAC declares `PROVIDE(SYSRTC_APP_IRQHandler = DefaultHandler)` in `device.x`, so a definition with this exact
/// name takes the place of the handler that does not return. `cortex-m-rt`'s `#[interrupt]` attribute is not available
/// here -- it needs the `device` feature, which the HAL does not enable -- and the vector's name is what the linker
/// looks for, not a detail of syntax.
#[no_mangle]
pub extern "C" fn SYSRTC_APP_IRQHandler() {
    efr32mg2x_hal::sysrtc::Sysrtc::acknowledge_compare_interrupt();
    WAKEUPS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

/// The SYSRTC counts at 32768 ticks per second.
const TICKS_1S: u32 = 32_768;

#[entry]
fn main() -> ! {
    let board = Board::take().unwrap();
    let led = board.output_on(Port::A, 7, false).expect("the pin is free");
    let rtc = board.sysrtc().expect("SYSRTC is handed out once");
    let sleep = board.sleep();

    // Before sleeping, once: the debugger has to survive EM2, or the report line is lost on the first sleep and what
    // is left is a silent board.
    sleep.keep_debugger();

    // The comparator's interrupt has to be enabled in the peripheral before the first `wfi`.
    rtc.unmask_interrupt();

    // ## Phase 1: the comparator alone, with no EM2 at all
    //
    // Two things were changed at once -- the sleep and the interrupt path -- and "one line then silence" does not say
    // which of the two failed. This phase takes the sleep out of the equation: if the comparator wakes the core here,
    // the problem is in EM2; if it stays silent, the comparator never fired and EM2 has no blame at all.
    defmt::info!("phase 1: comparator without EM2");
    // Before waiting for an interrupt, see whether there is a counter running. Four numbers say which of the three
    // things is missing: the peripheral not being on (enabled), the clock not making it count (running), or the
    // request for a compare being refused (armed). Without this, "it does not fire" has three causes and no suspect.
    let ticks_before = rtc.now();
    let powered = rtc.is_enabled();
    let counting = rtc.is_running();
    // A refusal is a result: without it, "it does not fire" had three causes and no culprit.
    let armed = rtc.schedule_in(TICKS_1S).unwrap_or(false);
    // A short pause is a measurement: if the counter did not move, there is no clock and no comparison will fire.
    for _ in 0..4_000_000 {
        cortex_m::asm::nop();
    }
    let ticks_after = rtc.now();
    defmt::info!(
        "counter: enabled={} running={} armed={} before={} after={} moved={}",
        powered,
        counting,
        armed,
        ticks_before,
        ticks_after,
        ticks_after.wrapping_sub(ticks_before)
    );
    let wakes_before_phase_1 = WAKEUPS.load(core::sync::atomic::Ordering::Relaxed);
    let mut spins = 0u32;
    while WAKEUPS.load(core::sync::atomic::Ordering::Relaxed) == wakes_before_phase_1 {
        cortex_m::asm::nop();
        spins += 1;
        if spins > 40_000_000 {
            defmt::info!("phase 1 FAILED: 40 M spins and the comparator never fired");
            break;
        }
    }
    if WAKEUPS.load(core::sync::atomic::Ordering::Relaxed) > wakes_before_phase_1 {
        defmt::info!("phase 1 ok: the comparator fired and the handler ran");
    }

    defmt::info!("EM2: 10 naps of ~1 s, SYSRTC waking the core");

    for i in 0..10u32 {
        led.set(true);
        // A refusal is a result: without it, "it does not fire" had three causes and no culprit.
        let armed = rtc.schedule_in(TICKS_1S).unwrap_or(false);
        let before = WAKEUPS.load(core::sync::atomic::Ordering::Relaxed);
        sleep.enter();
        // The handler has already cleared the flag; what is read here is the counter it raised.
        let after = WAKEUPS.load(core::sync::atomic::Ordering::Relaxed);
        let was_the_compare = after > before;
        led.set(false);
        defmt::info!(
            "wake #{} armed={} compare={} count={}",
            i,
            armed,
            was_the_compare,
            after
        );
    }

    defmt::info!(
        "end: 10 naps, {} wake-ups by the SYSRTC comparator",
        WAKEUPS.load(core::sync::atomic::Ordering::Relaxed)
    );

    // Quiet, but awake: entering EM2 again with no interrupt armed would mean this example never got to say what the
    // result was.
    loop {
        cortex_m::asm::nop();
    }
}
