//! pin: the pin, port and interrupt-channel types, and the refusal of a pin that does not exist.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `Port`, `Output`, `Input`, `EdgeWatch` and `PinError`. That is five public types, which the rule in `src/README.md` sends to their own page; the register-level story of `EdgeWatch` stays on its own doc comment, where it is read next to the type.
//!
//! ## What the types mean
//!
//! `Port` is `A` to `D`. `Output` carries an `active_low` flag so polarity is stated once and not rediscovered by each caller. `Input` has the internal pull-up on. `EdgeWatch` is one external-interrupt channel bound to the pin it watches. `PinError(u8)` is a pin index the port does not have.
//!
//! ## What a caller may assume
//!
//! A pin index is checked before it reaches a register: the registers hold four bits per pin, so an index outside `0..=15` would shift out of its field and rewrite a neighbouring channel, and `PinError` is the refusal. The fields are `pub(crate)`, so only this crate builds these values.

use crate::pac;

/// Which GPIO port a pin is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Port {
    /// PORTA.
    A,
    /// PORTB.
    B,
    /// PORTC.
    C,
    /// PORTD.
    D,
}

/// A push-pull output pin with a polarity.
///
/// `active_low` is not a preference: an LED wired to ground through a resistor lights when
/// the pin sinks current, and saying so here is what stops every caller from rediscovering
/// it (one of them, in this project, printed a "kept" label over a clock it had just written).
pub struct Output<'a> {
    pub(crate) gpio: &'a pac::gpio_s::RegisterBlock,
    pub(crate) port: Port,
    pub(crate) mask: u32,
    pub(crate) active_low: bool,
}

/// An input pin with the internal pull-up enabled.
///
/// A button that shorts to ground reads high at rest and low when pressed. Boards that add
/// their own pull-up are unaffected: two pull-ups in parallel is still a pull-up.
pub struct Input<'a> {
    pub(crate) gpio: &'a pac::gpio_s::RegisterBlock,
    pub(crate) port: Port,
    pub(crate) mask: u32,
}

/// One GPIO external-interrupt channel, bound to the pin it watches and the edges it reacts to.
///
/// ## What the registers actually say, and why this is written in nibbles
///
/// The 2025.6.2 SVD and the vendor header agree on the layout, and both differ from what one expects from the
/// Series 1 parts: an external interrupt is **not** pointed at (port, pin) with a single 7-bit field. The port is a
/// two-bit field in `EXTIPSELL` (`EXTIPSELH` for channels 8..15), the pin is a two-bit field in `EXTIPINSELL`
/// (`EXTIPINSELH`), and the two bits hold the pin's index **inside its group of four**. The emlib macro says the
/// same thing from the caller's side: `GPIO_INTNO_PIN_VALID(intNo, pin)` requires
/// `(intNo & ~3) == (pin & ~3)`. Measured 2026-11-26: channel 3 on port C, pin 3 reads back `EXTIPSEL = 0x2000`
/// and `EXTIPINSELL = 0x3000`, which is that encoding with both nibbles non-zero.
///
/// So a channel can only watch within its own group: channel `n` watches pin `(n & 0xC) | v` for `v` in `0..4`.
/// [`Board::watch_edges`](crate::board::Board::watch_edges) binds channel `n = pin`, which is always legal, and the
/// PRS refuses channels above 7 because the vendor signal table only names `GPIOPIN0..7`.
///
/// ## The edges, and what they are not
///
/// `EXTIRISE`/`EXTIFALL` arm the GPIO's own interrupt flag. They are **not** the path the PRS takes: measured
/// 2026-11-26, a channel with `EXTIRISE` cleared and only `EXTIFALL` armed still let four rising pad edges drive four
/// conversions, because the asynchronous signal carries the pad's level. Configuring both edges remains the right
/// default — a caller of this type is normally asking for an interrupt as well.
///
/// ## The flag
///
/// `IF` is the sticky per-channel flag. As on LETIMER (measured 2026-11-26), writing a one to `IF` sets it; it is
/// cleared through the alias window at `IF + 0x2000`. Measured for this block as well: after eight edges `IF` read
/// `0x9` (channels 0 and 3) and `clear()` on channel 3 left `0x1`, so the alias clears the channel it names and no
/// other.
pub struct EdgeWatch<'a> {
    pub(crate) gpio: &'a pac::gpio_s::RegisterBlock,
    pub(crate) channel: u8,
}

/// A pin number this part does not have.
///
/// A pin is not a number the caller can supply freely: the registers hold four bits per pin, so an index of 20 shifts
/// outside its field and rewrites the neighbouring channel's configuration. The refusal is why this type exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinError(pub u8);

impl core::fmt::Display for PinError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "pin {} does not exist on this port (0..=15)", self.0)
    }
}
