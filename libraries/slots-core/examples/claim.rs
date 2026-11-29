//! Show the claim table refusing a second hand-out.
//!
//! Run: `cargo run --target x86_64-unknown-linux-gnu -p efr32mg2x-slots-core --example claim`
//!
//! This is the half of review finding F10 that can be shown without a board. The other half — that `Board` actually
//! routes every `steal()` through this table — is measured on the part by `hal_one_of_each`.

use efr32mg2x_slots_core::{Slot, Slots, Taken};

fn main() {
    let mut failures = 0;

    let mut slots = Slots::new();

    // The first ask is the normal path.
    match slots.claim(Slot::Sysrtc) {
        Ok(()) => println!("sysrtc: first request accepted"),
        Err(e) => {
            println!("sysrtc: the first request was refused with {e:?} -- nothing would work");
            failures += 1;
        }
    }

    // The second is the one this exists for.
    match slots.claim(Slot::Sysrtc) {
        Ok(()) => {
            println!("sysrtc: the SECOND request was accepted -- two owners of one counter");
            failures += 1;
        }
        Err(Taken(slot)) => println!("sysrtc: second request refused, as it should be ({slot:?})"),
    }

    // And a different peripheral still gets its own slot: the refusal is per slot, not a global stop.
    match slots.claim(Slot::I2c1) {
        Ok(()) => println!("adc: request accepted after the sysrtc refusal"),
        Err(e) => {
            println!("adc: refused with {e:?} -- the refusal is global, which does not do");
            failures += 1;
        }
    }

    // The near-miss that keeps the checks above honest: the slot refused twice is still marked taken.
    if slots.is_taken(Slot::Sysrtc) && !slots.is_taken(Slot::Wdog) {
        println!("state: sysrtc taken, wdog free");
    } else {
        println!("state: the table does not reflect what was asked for");
        failures += 1;
    }

    if failures == 0 {
        println!("PASS claim: one per peripheral, and the second is refused");
    } else {
        println!("FAIL claim: {failures} deviations");
        std::process::exit(1);
    }
}
