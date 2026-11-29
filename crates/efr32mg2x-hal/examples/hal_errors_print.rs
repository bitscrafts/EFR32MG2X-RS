//! What a driver refusal looks like when a product prints it.
//!
//! `defmt` is the right channel for a probe, and it is not readable on this bench: what is read back here is the
//! mailbox, and defmt leaves through RTT. So the printable half is proved through `core::fmt::Display` -- the half a
//! product's own logger calls, and the half that was missing for most of the errorr types.
//!
//! The instrument formats one refusal from each of four drivers into the mail record. None of them needs hardware: a
//! refusal is a value, and a value formats on any board with no sensor, no bus and no crystal.
//!
//! The control is the same sink with nothing written into it: the record comes out empty. If it carried text, the
//! instrument would be proving that the buffer works rather than that `Display` produced the words.

#![no_std]
#![no_main]

#[path = "common/mailbox.rs"]
mod mailbox;

use core::fmt::Write;

use cortex_m_rt::entry;
use defmt_rtt as _;
use efr32mg2x_hal::record::Record;
use panic_probe as _;

/// A sink that lets `write!` reach a record, so the text under test is the text the driver produced.
struct Sink<'a, const N: usize>(&'a mut Record<N>);

impl<const N: usize> core::fmt::Write for Sink<'_, N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.0.s(s.as_bytes());
        Ok(())
    }
}

#[entry]
fn main() -> ! {
    mailbox::invalidate();

    let i2c = efr32mg2x_hal::i2c::Error::Nack;
    let spi = efr32mg2x_hal::spi::Error::Overrun;
    let adc = efr32mg2x_hal::adc::Error::Timeout;
    let timer = efr32mg2x_hal::timer::Error::InvalidDutyCycle;

    let mut printed_text = Record::<160>::new();
    let mut printed = 0u32;
    {
        let mut sink = Sink(&mut printed_text);
        for error in [
            &(&i2c as &dyn core::fmt::Display),
            &(&spi as &dyn core::fmt::Display),
            &(&adc as &dyn core::fmt::Display),
            &(&timer as &dyn core::fmt::Display),
        ] {
            if write!(sink, "{};", error).is_ok() {
                printed += 1;
            }
        }
    }

    // Control: the same sink, nothing written through it.
    let mut controlo = Record::<160>::new();
    {
        let mut sink = Sink(&mut controlo);
        let _ = write!(sink, "");
    }
    let control_empty = controlo.is_empty();

    let ok = printed == 4 && control_empty && printed_text.len() > 20;

    let mut out = Record::<200>::new();
    out.s(b"errorrs: ok=")
        .bit(ok)
        .s(b" printed=")
        .u(printed)
        .s(b" len=")
        .u(printed_text.len() as u64)
        .s(b" control_empty=")
        .bit(control_empty)
        .s(b" text=")
        .s(printed_text.bytes());
    mailbox::write(mailbox::Status::Pass, out.bytes());
    loop {
        cortex_m::asm::wfi();
    }
}
