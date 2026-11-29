//! dwt: the cycle counter, for the measurements a duration cannot make.
//!
//! ## What it is
//!
//! The Data Watchpoint and Trace cycle counter of the Cortex-M33, exposed as `cycles` and `since`, with
//! `cycles_to_us` to turn a count into a duration at a known core frequency. It is the instrument behind every number in
//! this repository that says how long a call takes.
//!
//! ## What it guarantees
//!
//! A count is a count: `since` subtracts two readings and returns the difference, and `cycles_to_us` does the division
//! against the frequency it was given, so a wrong answer traces to a wrong frequency rather than to the conversion.
//!
//! ## What it does not do
//!
//! It does not enable itself, and it does not pretend to be portable across a sleep: the counter keeps counting in the
//! low-power modes this part allows, but a product that stops the core clock must not read a duration across the gap as
//! if the core had been running. It measures; it does not decide.
//!
//! ## The registers it touches
//!
//! The core's `DWT` block, through the generated access layer -- control, cycle count and the comparator registers it
//! leaves alone.

use cortex_m::peripheral::DWT;

/// The counter was enabled and did not advance.
///
/// Not a hardware fault: it is the normal state of this part when no debug session is attached. Read it as "this
/// instrument is unavailable here", not as "the code is broken".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DwtError {
    /// `CYCCNT` did not change over the probe window; the debug domain is almost certainly powered down.
    NotRunning,
}

/// How many reads to spend proving the counter moves before giving up on it.
///
/// One read is a handful of cycles, so this is a few thousand cycles — microseconds at any core clock this part runs
/// at, and far longer than the gap between two `CYCCNT` increments.
const PROBE_READS: u32 = 4096;

/// Enable the trace subsystem and the cycle counter, and prove that it counts. Returns the current count.
///
/// Returns [`DwtError::NotRunning`] when the counter stands still, which is what this part does without a debug
/// session attached. The error must be handled: a frozen counter silently reported as zero is the defect this
/// signature exists to prevent.
///
/// # Safety
///
/// The caller takes ownership of the DWT: nothing else in the program may reconfigure `DEMCR` or `DWT->CTRL`. On a chip
/// with a debugger attached the trace unit may already be in use.
pub unsafe fn start() -> Result<u32, DwtError> {
    let mut core = cortex_m::Peripherals::steal();
    core.DCB.enable_trace();
    // The counter must be cleared before it is enabled: a stale CYCCNT makes the first measured interval look like a
    // wrap.
    core.DWT.cyccnt.write(0);
    core.DWT.enable_cycle_counter();

    let first = cycles();
    for _ in 0..PROBE_READS {
        if cycles() != first {
            return Ok(first);
        }
    }
    Err(DwtError::NotRunning)
}

/// The cycle counter, read with the pointer rather than a stolen peripheral.
///
/// Only meaningful after [`start`] returned `Ok`: with the counter stopped this returns a constant, which is why the
/// entry point is the one that checks.
#[inline]
#[must_use]
pub fn cycles() -> u32 {
    // SAFETY: DWT lives at a fixed address and CYCCNT is a read-only counter here.
    unsafe { (*DWT::PTR).cyccnt.read() }
}

/// Cycles elapsed since `since`, wrapping once.
#[inline]
#[must_use]
pub fn since(since: u32) -> u32 {
    cycles().wrapping_sub(since)
}

/// Convert cycles to microseconds, given the CPU frequency.
#[must_use]
pub fn cycles_to_us(cycles: u32, sysclk_hz: u32) -> u32 {
    if sysclk_hz == 0 {
        return 0;
    }
    ((u64::from(cycles) * 1_000_000) / u64::from(sysclk_hz)) as u32
}

impl core::fmt::Display for DwtError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NotRunning => "dwt: not running",
        })
    }
}
