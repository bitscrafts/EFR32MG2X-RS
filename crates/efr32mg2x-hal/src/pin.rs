//! Pin-level primitives: the HAL's lowest layer above the registers.
//!
//! Nothing here knows which board it is on. A pin is a port, a bit and a polarity; which
//! pins a board uses is the BSP's business. That separation is what lets the same driver
//! serve two boards — and it is the rule this crate broke for months by naming PC03, PC01,
//! PC04, PD5 and PA7 in its own board module.

use crate::pac;

pub use crate::cores::slots::{PinBusy, Pins};

/// Open the GPIO bus clock, once.
///
/// A bus clock that is off does not answer: the first write to `PORTA_MODEL` faults with a precise bus error, which
/// reads exactly like a driver bug and is not one. The board does this while it takes the peripherals, so every board
/// example gets it for free -- and every product without a board has to call it before the first pin, which is what
/// makes this a chip-level function rather than something the board hides. Measured 2026-11-28: `hal_no_board` without
/// this call faults before it can record; with it, the record appears.
///
/// Idempotent: setting an already-set gate bit changes nothing.
pub fn enable_clock(cmu: &crate::pac::CmuS) {
    cmu.clken0().modify(|_r, w| w.gpio().set_bit());
}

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

/// `MODE n` values from the GPIO model registers (`gpio_s::porta_model::Mode0`).
///
/// Only the ones this crate configures are named; the rest are documented in the reference
/// manual and adding one here is a one-line change.
pub mod mode {
    /// Input buffer off; the pull-up applies if `DOUT` is set.
    pub const DISABLED: u32 = 0;
    /// Input enabled, no pull.
    pub const INPUT: u32 = 1;
    /// Input enabled with a pull-up (the pull-up is selected by `DOUT = 1`).
    pub const INPUT_PULL: u32 = 2;
    /// Push-pull output.
    pub const PUSH_PULL: u32 = 4;
    /// Open-drain output: pulls low, releases high; the pull-up brings it back.
    pub const WIRED_AND: u32 = 8;
}

/// The bit offset of one pin's 4-bit `MODE` field, refusing an index no port on this part has.
///
/// Split out of [`set_mode`] so the part that decides *which* pin is touched can run on the host: the register write
/// cannot, and the arithmetic is where the silent corruption lived. `20 % 8` is 4, so an unchecked index 20 lands on
/// half-port offset 16 -- PA12's field -- and rewrites a pin nobody named. A test that pins this is a test that fails
/// if anyone reintroduces the `% 8` without the range check.
pub(crate) fn mode_shift(pin: u8) -> u32 {
    assert!(
        pin < 16,
        "pin index {pin} is outside 0..=15 for any port on this part"
    );
    4 * u32::from(pin % 8)
}

/// Set the mode of one pin without disturbing the other seven on the same half-port.
///
/// Pins 0..7 live in `MODEL`, pins 8..15 in `MODEH`, four bits each. A blind write to those
/// registers reconfigures every other pin that shares them, which is how a bus silently
/// breaks whatever else is on the port — so the read-modify-write below is not tidiness.
/// # A pin index outside the port is a panic, not a debug assertion
///
/// `debug_assert!` here was a silent corruption in every release build: `output_on(Port::A, 20, ..)` computed a shift of
/// 16 and rewrote **PA12**'s mode field, because `20 % 8` is 4 and the mask moves to the next half-port. Every gate and
/// example build in this workspace is `--release`, so the assertion this file relied on had never been compiled in. A
/// panic on a programming error is a halt one can see; a pin silently reconfigured is a bus that fails later, somewhere
/// else. (Found by an outside review, 2026-11-27, B4.)
pub(crate) fn set_mode(gpio: &pac::gpio_s::RegisterBlock, port: Port, pin: u8, value: u32) {
    assert!(
        pin < 16,
        "pin index {pin} is outside 0..=15 for any port on this part"
    );
    if matches!(port, Port::B | Port::D) {
        assert!(
            pin < 8,
            "port {port:?} exposes pins 0..=7 only; {pin} is a wiring error"
        );
    }
    let shift = mode_shift(pin);
    let clear = !(0xF << shift);
    let set = (value & 0xF) << shift;

    // A macro because the four MODEL/MODEH register types differ, and the write is the same
    // expression in each. The value `modify` returns is the register's contents; this setter
    // only wants the side effect, so it is dropped explicitly.
    macro_rules! write {
        ($reg:expr) => {{
            // SAFETY: one 4-bit `MODE` field is replaced. `clear` and `set` are derived from `pin % 8` and a value from
        // `mode::*`, and the mask keeps every other pin that shares the register.
        let _ = $reg.modify(|r, w| unsafe { w.bits((r.bits() & clear) | set) });
        }};
    }
    // One critical section for the whole read-modify-write. `MODEH` is one word for eight pins, and two pins on one
    // port are owned by two different handles: the claim table makes the *handles* unique, not the register they
    // share, so a mode change interrupted between its read and its write loses the other pin's field. `toggle` and
    // `set` already took this section; the mode write was the one that did not.
    critical_section::with(|_cs| {
        match (port, pin < 8) {
            (Port::A, true) => write!(gpio.porta_model()),
            (Port::A, false) => write!(gpio.porta_modeh()),
            (Port::C, true) => write!(gpio.portc_model()),
            (Port::C, false) => write!(gpio.portc_modeh()),
            (Port::B, true) => write!(gpio.portb_model()),
            (Port::D, true) => write!(gpio.portd_model()),
            // PORTB and PORTD have no MODEH in this package's SVD because those ports expose
            // only pins 0..7 here; a pin index above 7 on them is a wiring error, not a register
            // to invent.
            // Unreachable: the assertion above has already refused a port with no MODEH. Kept as a total match rather than
            // a `_` arm, so that adding a port to the enum is a compile error and not a silent no-op.
            (Port::B | Port::D, false) => unreachable!("port has no pins above 7, refused above"),
        }
    });
}

/// The offset of one port's `DOUT` inside the GPIO block.
///
/// The alias windows at `+0x1000` (set) and `+0x2000` (clear) are addressed relative to the block, so a single-pin
/// write needs the register's offset rather than its address. Taken from the PAC rather than typed: the port
/// registers do not follow one pattern, and a hand-computed offset that drifts is a write to the wrong register.
fn dout_offset(port: Port) -> usize {
    let base = pac::GpioS::ptr() as usize;
    // SAFETY: `GpioS::ptr()` is this block's base. Taking the address of a register inside it neither reads nor writes
    // it, and the same pointer is what `Periph::deref` hands out everywhere else in this crate.
    let block = unsafe { &*pac::GpioS::ptr() };
    let register = match port {
        Port::A => block.porta_dout() as *const _ as usize,
        Port::B => block.portb_dout() as *const _ as usize,
        Port::C => block.portc_dout() as *const _ as usize,
        Port::D => block.portd_dout() as *const _ as usize,
    };
    register - base
}

/// Drive one pin's output latch with a single store, through the alias windows.
///
/// Measured on the board, 2026-11-28, two identical boots -- and the instrument that would have caught the assumption
/// had it been in the tree earlier:
///
/// ```text
/// gpio-alias: dout=64 p=1 s=1 c=1 n=1 modeh=60
/// ```
///
/// `s` is one store to `base + 0x1000 + 0x40` setting the pin, `c` one store to `base + 0x2000 + 0x40` clearing it, `p`
/// the plain read-modify-write as the control that the pin moves at all, and `n` the same window aimed at
/// `PORTA_MODEH` (0x3c) leaving the pin alone, so the window routes by register.
///
/// This is why `Pin::set` needs no critical section and can be called from an interrupt: no other pin's bit can be
/// lost, because no other pin's bit is written.
fn write_dout_bit(port: Port, mask: u32, level: bool) {
    let base = pac::GpioS::ptr() as usize;
    let register = dout_offset(port);
    // SAFETY: the caller guarantees the mask is one pin of a port this crate owns, and both windows only modify the
    // bits written as ones in the value. A read of these aliases is meaningless, which is why the PAC module offers
    // only writes.
    unsafe {
        if level {
            pac::aliases::set(base, register, mask)
        } else {
            pac::aliases::clr(base, register, mask)
        }
    }
}

/// Read a whole port's output latch.
pub(crate) fn read_dout(gpio: &pac::gpio_s::RegisterBlock, port: Port) -> u32 {
    match port {
        Port::A => gpio.porta_dout().read().bits(),
        Port::B => gpio.portb_dout().read().bits(),
        Port::C => gpio.portc_dout().read().bits(),
        Port::D => gpio.portd_dout().read().bits(),
    }
}

/// Write a whole port's output latch.
pub(crate) fn write_dout(gpio: &pac::gpio_s::RegisterBlock, port: Port, bits: u32) {
    // SAFETY: `DOUT` is a whole-port output word and `bits` is the mask the caller asked for; writing the word is
    // the only way to set several pins at once, and the arm chosen is the port the caller named.
    match port {
        Port::A => gpio.porta_dout().write(|w| unsafe { w.bits(bits) }),
        Port::B => gpio.portb_dout().write(|w| unsafe { w.bits(bits) }),
        Port::C => gpio.portc_dout().write(|w| unsafe { w.bits(bits) }),
        Port::D => gpio.portd_dout().write(|w| unsafe { w.bits(bits) }),
    };
}

/// Read a whole port's input register.
pub(crate) fn read_din(gpio: &pac::gpio_s::RegisterBlock, port: Port) -> u32 {
    match port {
        Port::A => gpio.porta_din().read().bits(),
        Port::B => gpio.portb_din().read().bits(),
        Port::C => gpio.portc_din().read().bits(),
        Port::D => gpio.portd_din().read().bits(),
    }
}

/// A push-pull output pin with a polarity.
///
/// `active_low` is not a preference: an LED wired to ground through a resistor lights when
/// the pin sinks current, and saying so here is what stops every caller from rediscovering
/// it (one of them, in this project, printed a "kept" label over a clock it had just written).
pub struct Output<'a> {
    gpio: &'a pac::gpio_s::RegisterBlock,
    port: Port,
    mask: u32,
    active_low: bool,
}

impl<'a> Output<'a> {
    /// Configure one pin as a push-pull output, starting in the off state.
    ///
    /// Takes the **claim table** as an argument, and that is the point: a pin somebody else already drives is a pin
    /// whose mode and latch the two of them will overwrite in turn, invisibly. `Board` keeps one table for its own
    /// hand-outs; a product without a board keeps its own, which is what makes this callable outside the board at all.
    pub fn new(
        gpio: &'a pac::gpio_s::RegisterBlock,
        pins: &mut crate::cores::slots::Pins,
        port: Port,
        pin: u8,
        active_low: bool,
    ) -> Result<Self, crate::cores::slots::PinBusy> {
        pins.claim(crate::route::port_number(port), pin)?;
        set_mode(gpio, port, pin, mode::PUSH_PULL);
        let mask = 1 << pin;
        // Off is "not asserted": high for an active-low pin, low for an active-high one.
        let latch = if active_low {
            read_dout(gpio, port) | mask
        } else {
            read_dout(gpio, port) & !mask
        };
        write_dout(gpio, port, latch);
        Ok(Self {
            gpio,
            port,
            mask,
            active_low,
        })
    }

    /// Assert or release the pin, honouring the polarity it was built with.
    ///
    /// ## Why this is inside a critical section
    ///
    /// Because it still reads the whole port and writes it back. It does not have to: this statement used to say
    /// that `DOUT` has no atomic set/clear and cite "zero occurrences of `DOUTSET`/`DOUTCLR` in the reference manual
    /// and the SVD". The SVD has none because an alias is not an SVD register; the silicon has the standard Series 2
    /// windows, and they reach `DOUT`. Measured on the board, 2026-11-28, two identical boots
    /// (`examples/hal_gpio_alias.rs`, which has its own control):
    ///
    ///     gpio-alias: dout=64 p=1 s=1 c=1 n=1 modeh=60
    ///
    /// `s` is a single write to `base + 0x1000 + 0x40` setting the pin, `c` a single write to `base + 0x2000 + 0x40`
    /// clearing it, `p` the plain read-modify-write as the control, and `n` the same window aimed at `PORTA_MODEH`
    /// (0x3c) leaving the pin alone -- so the window routes by register and is not "anything moves the pin".
    ///
    /// So a single-pin write can be one indivisible store, and the read-modify-write this function still does is a
    /// choice, not a constraint. Converting it is the next step here; until then the critical section is what keeps
    /// the pair indivisible, and it is the reason this function cannot be used from an interrupt.
    pub fn set(&self, on: bool) {
        write_dout_bit(self.port, self.mask, on != self.active_low);
    }

    /// Assert the pin.
    /// What the pad is actually at, which is not always what this handle last asked for.
    ///
    /// An output that reads back is how a caller checks a short to ground, a driver that cannot hold the level, or a
    /// pad somebody else is also writing -- the last of which the pin claim refuses, but a `USART` or a PRS owner is
    /// not a GPIO handle and is not covered by it. Reads `DIN`, so it is the pin, not the latch.
    #[must_use]
    pub fn is_high(&self) -> bool {
        read_din(self.gpio, self.port) & self.mask != 0
    }

    /// Drive the pad to the level this handle calls **on**, which is low when `active_low` was asked for.
    pub fn on(&self) {
        self.set(true);
    }

    /// Release the pin.
    pub fn off(&self) {
        self.set(false);
    }

    /// Invert the pin.
    ///
    /// Same read-modify-write as [`Self::set`], so the same critical section. Whether the `+0x3000` toggle window
    /// reaches `DOUT` is **not** measured here -- `hal_gpio_alias` measured `+0x1000` (set) and `+0x2000` (clear) only,
    /// and a window that was assumed rather than measured is how this function got its wrong reason in the first
    /// place.
    pub fn toggle(&self) {
        critical_section::with(|_cs| {
            write_dout(
                self.gpio,
                self.port,
                read_dout(self.gpio, self.port) ^ self.mask,
            );
        });
    }
}

/// An input pin with the internal pull-up enabled.
///
/// A button that shorts to ground reads high at rest and low when pressed. Boards that add
/// their own pull-up are unaffected: two pull-ups in parallel is still a pull-up.
pub struct Input<'a> {
    gpio: &'a pac::gpio_s::RegisterBlock,
    port: Port,
    mask: u32,
}

impl<'a> Input<'a> {
    /// An input with the internal pull-up, claimed the same way an output is.
    pub fn with_pull_up(
        gpio: &'a pac::gpio_s::RegisterBlock,
        pins: &mut crate::cores::slots::Pins,
        port: Port,
        pin: u8,
    ) -> Result<Self, crate::cores::slots::PinBusy> {
        pins.claim(crate::route::port_number(port), pin)?;
        set_mode(gpio, port, pin, mode::INPUT_PULL);
        // The pull-up is selected by the output latch, not by the mode alone.
        write_dout(gpio, port, read_dout(gpio, port) | (1 << pin));
        Ok(Self {
            gpio,
            port,
            mask: 1 << pin,
        })
    }

    /// True while the pin is pulled low — the pressed state of a button to ground.
    pub fn is_low(&self) -> bool {
        read_din(self.gpio, self.port) & self.mask == 0
    }

    /// True while the pad reads high.
    pub fn is_high(&self) -> bool {
        read_din(self.gpio, self.port) & self.mask != 0
    }

    /// Choose which way the internal pull resistor drives the pin.
    ///
    /// In the pull mode, the output latch is not a data output — it selects the resistor: `true` ties the pad
    /// towards VDD, `false` towards ground. On a pin with nothing attached that makes the latch a slow but real
    /// edge generator, which is how a probe with no jumper wire can drive the edge detector.
    pub fn set_pull_up(&self, up: bool) {
        let latch = if up {
            read_dout(self.gpio, self.port) | self.mask
        } else {
            read_dout(self.gpio, self.port) & !self.mask
        };
        write_dout(self.gpio, self.port, latch);
    }
}

/// The external-interrupt channel a pin drives, or a refusal.
///
/// Split out of [`EdgeWatch::bind`] so it can be tested without a register block: the arithmetic is the part that was
/// wrong, not the register writes.
pub(crate) fn channel_for(pin: u8) -> Result<u8, PinError> {
    if pin < 16 {
        Ok(pin)
    } else {
        Err(PinError(pin))
    }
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
    gpio: &'a pac::gpio_s::RegisterBlock,
    channel: u8,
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

/// Offset of `IF` in the GPIO block; the vendor header and the PAC agree on `0x420`.
const IF_OFFSET: usize = 0x420;

/// Offset added to a register to reach its clear alias. The LETIMER record measured the same `+0x2000` window.
const CLR_ALIAS: usize = 0x2000;

impl<'a> EdgeWatch<'a> {
    /// Point external-interrupt `channel = pin` at `port`/`pin`, with the requested edges, and clear its flag.
    pub(crate) fn bind(
        gpio: &'a pac::gpio_s::RegisterBlock,
        port: Port,
        pin: u8,
        rising: bool,
        falling: bool,
    ) -> Result<Self, PinError> {
        // A refusal, not `debug_assert!`: in a release build the assertion is *gone*, and a pin of 20 then computes
        // `1 << 20` and a shift of `4 * 4` into the wrong register -- silently reconfiguring another channel. The same
        // defect was fixed in `set_mode` and left here.
        let channel = channel_for(pin)?;
        let bit = 1u32 << channel;
        let shift = 4 * u32::from(channel % 8);
        let field = 0x3u32 << shift;

        // One macro, because every write below is the same shape: a read-modify-write of one register with a mask
        // that holds only this channel's bits. The four select registers have different generated types, and a note
        // repeated six times is a note nobody reads.
        macro_rules! merge {
            ($reg:expr, $mask:expr, $value:expr) => {{
                // SAFETY: `$mask` is the complement of this channel's own field (or that field itself), so every
                // other channel's bits keep their value; `channel < 16` and the field width is two bits, so the
                // shifted value cannot leave its nibble.
                $reg.modify(|r, w| unsafe { w.bits((r.bits() & $mask) | $value) });
            }};
        }

        // Both edge masks off first: a channel left armed by an earlier configuration keeps generating edges while
        // the port and pin fields are being rewritten, which is an edge from the old pin attributed to the new one.
        //
        // One critical section for all six writes, for the reason the mode write needed one: `EXTIPINSELl`, the two
        // masks and the channel flags are per-port words shared by every channel, while the claim table makes only the
        // *pins* unique. An interrupt taking its own channel between two of these writes would see a half-written
        // binding and could have its own field overwritten by ours.
        critical_section::with(|_cs| {
            merge!(gpio.extirise(), !bit, 0);
            merge!(gpio.extifall(), !bit, 0);

            let port_bits = match port {
                Port::A => 0u32,
                Port::B => 1,
                Port::C => 2,
                Port::D => 3,
            };
            let port_word = port_bits << shift;
            let pin_word = (u32::from(pin) & 0x3) << shift;
            if channel < 8 {
                merge!(gpio.extipsell(), !field, port_word);
                merge!(gpio.extipinsell(), !field, pin_word);
            } else {
                merge!(gpio.extipselh(), !field, port_word);
                merge!(gpio.extipinselh(), !field, pin_word);
            }

            if rising {
                merge!(gpio.extirise(), !bit, bit);
            }
            if falling {
                merge!(gpio.extifall(), !bit, bit);
            }
        });

        let watch = Self { gpio, channel };
        // A flag left over from whatever the channel watched before would be read as this pin's first edge.
        watch.clear();
        Ok(watch)
    }

    /// The external-interrupt channel this watch drives, which is also the PRS `SIGSEL` for `SOURCE = GPIO`.
    pub fn channel(&self) -> u8 {
        self.channel
    }

    /// Arm or disarm the two edge masks, leaving the channel's binding and its flag alone.
    ///
    /// [`Self::bind`] picks the edges once and a caller that wants the other polarity builds a second watch. This
    /// rewrites the same two bits in place, which is what a measurement needs: with both masks off the detector
    /// produces no flag at all, and the binding is still the one under test.
    pub fn set_edges(&self, rising: bool, falling: bool) {
        let bit = 1u32 << self.channel;
        let rise = if rising { bit } else { 0 };
        let fall = if falling { bit } else { 0 };
        // SAFETY: each write replaces this channel's own bit and keeps every other channel's, the same mask argument
        // `bind` makes above.
        self.gpio
            .extirise()
            .modify(|r, w| unsafe { w.bits((r.bits() & !bit) | rise) });
        self.gpio
            .extifall()
            .modify(|r, w| unsafe { w.bits((r.bits() & !bit) | fall) });
    }

    /// The whole `IF` word, for a probe that reports what the hardware latched rather than what it expected.
    pub fn flags(&self) -> u32 {
        self.gpio.if_().read().bits()
    }

    /// The port and pin select words this channel sits in, as they read back.
    ///
    /// Channels 8..15 live in the `*H` registers, so a caller comparing the two channels also compares the two
    /// registers; the value is the whole word, not the channel's own nibble, because a nibble that was not written
    /// is exactly the thing worth seeing.
    pub fn selection(&self) -> (u32, u32) {
        if self.channel < 8 {
            (
                self.gpio.extipsell().read().bits(),
                self.gpio.extipinsell().read().bits(),
            )
        } else {
            (
                self.gpio.extipselh().read().bits(),
                self.gpio.extipinselh().read().bits(),
            )
        }
    }

    /// True while this channel's flag is latched.
    pub fn pending(&self) -> bool {
        self.flags() & (1u32 << self.channel) != 0
    }

    /// Clear this channel's flag through the alias window.
    pub fn clear(&self) {
        let address = self.gpio as *const _ as usize + IF_OFFSET + CLR_ALIAS;
        // SAFETY: the alias window maps the same `IF` word with write-one-to-clear semantics, and the mask is this
        // channel's own bit, so no other channel's flag is touched.
        unsafe { core::ptr::write_volatile(address as *mut u32, 1u32 << self.channel) }
    }
}

#[cfg(test)]
mod tests {
    use super::mode_shift;

    #[test]
    fn the_shift_stays_inside_its_half_port() {
        assert_eq!(mode_shift(0), 0);
        assert_eq!(mode_shift(7), 28);
        assert_eq!(mode_shift(8), 0, "pin 8 starts the upper half-port");
        assert_eq!(mode_shift(15), 28);
    }

    #[test]
    #[should_panic(expected = "outside 0..=15")]
    fn pin_20_is_refused_instead_of_landing_on_pa12() {
        // The defect this pins: 20 % 8 == 4, so the old unchecked arithmetic wrote PA12's field.
        mode_shift(20);
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    /// A pin outside 0..=15 is refused, and the boundary is the boundary: 15 is a pin, 16 is not.
    ///
    /// The arithmetic this guards is `1 << pin` and a four-bit field at `4 * pin`. With `pin = 20` those write into the
    /// next channel's field -- in a release build, silently, because the check used to be a `debug_assert!`, which a
    /// release build does not have.
    #[test]
    fn an_edge_channel_needs_a_pin_that_exists() {
        assert_eq!(channel_for(20), Err(PinError(20)));
        assert_eq!(channel_for(16), Err(PinError(16)));
        assert_eq!(channel_for(15), Ok(15));
        assert_eq!(channel_for(0), Ok(0));
    }
}
