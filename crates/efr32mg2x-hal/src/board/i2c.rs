//! i2c: the two on-chip masters, the bit-banged bus, and the pins either of them needs.

use super::*;

use efr32mg2x_pac as pac;

impl Board {
    /// The hardware I2C0, with its clock enabled and its two lines still unrouted.
    ///
    /// `hfclk` is passed in rather than read here: the `Board` holds the CMU inside `Peripherals`
    /// and does not own a `FrozenClocks`, so it would have to guess the frequency. The caller knows
    /// it -- `clocks.hfclk()` -- and a wrong frequency here is a wrong bus rate, which shows up as a
    /// device that never acknowledges.
    ///
    /// Route the pins before using it: [`Board::route_i2c0`].
    pub fn i2c0(
        &self,
        config: crate::i2c::Config,
        hfclk: crate::clock::Hertz,
    ) -> Result<crate::i2c::I2c0, Handout<()>> {
        self.claim(crate::cores::slots::Slot::I2c)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.i2c0().set_bit());
        // SAFETY: `Board` took `Peripherals` once and holds every singleton for the life of the program. Handing I2C0
        // out here is the only path a caller has to it, and no second `steal()` can happen while the board owns the tree.
        Ok(crate::i2c::I2c0::new(
            unsafe { pac::I2c0Ns::steal() },
            config,
            hfclk,
        ))
    }

    /// Hands out `I2C1` — the second bus, with its own clock-enable bit and its own pins.
    ///
    /// ## Why this exists
    ///
    /// `i2c::I2c1` was public and documented with a constructor that took a `&FrozenClocks`, which this board keeps
    /// private because it owns the CMU: the driver was reachable by nobody. A review found it on 2026-11-27; it is the
    /// same defect `I2c0::new` had, and the fourth of its class.
    ///
    /// It is **unmeasured**: no record exists of a transaction on this bus, because the board's I2C sensor sits on
    /// I2C0 and nothing has been wired to I2C1. It compiles, it claims its slot, and it is listed as unmeasured in
    /// `docs/04-reference/COVERAGE-BOUNDARY-2026-11-25.md` rather than implied to work.
    pub fn i2c1(
        &self,
        config: crate::i2c::Config,
        hfclk: crate::clock::Hertz,
    ) -> Result<crate::i2c::I2c1, Handout<()>> {
        self.claim(crate::cores::slots::Slot::I2c1)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.i2c1().set_bit());
        // SAFETY: `Board` took `Peripherals` once and holds every singleton for the life of the program. This is the
        // only path a caller has to I2C1, and the slot above makes a second one a refusal rather than an aliased bus.
        Ok(crate::i2c::I2c1::new(
            unsafe { pac::I2c1S::steal() },
            config,
            hfclk,
        ))
    }

    /// Points I2C0's SCL and SDA at real pins, and puts those pins in open-drain.
    ///
    /// ## Why the Board does this and not the caller
    ///
    /// The routing registers live on the GPIO block and the pin-mode registers on the port, both
    /// reached through the PAC. Handing that to a caller would put the generated crate in the HAL's
    /// public API, which is the one thing the layering keeps out: a caller must never have to name
    /// `pac::GpioNs` to drive an I2C bus.
    ///
    /// ## What it writes, and in what order
    ///
    /// The pin mode first, then the route, then the enable. A signal enabled before its pin is
    /// driven correctly puts a floating line on the bus for a few cycles.
    ///
    /// Only port B is wired: that is where this board's I2C lives (SDA = PB2, SCL = PB3). Any other
    /// port is refused rather than routed by the arithmetic and left undriven.
    pub fn route_i2c0(
        &self,
        scl: (crate::pin::Port, u8),
        sda: (crate::pin::Port, u8),
        mode: crate::route::PinMode,
    ) -> Result<(), crate::route::RouteError> {
        use crate::pin::Port;
        use crate::route::{route_value, RouteError};

        if !matches!(scl.0, Port::B) || !matches!(sda.0, Port::B) {
            return Err(RouteError::PortDoesNotExist(0));
        }
        if scl.1 > crate::route::PIN_MAX {
            return Err(RouteError::PinDoesNotExist(scl.1));
        }
        if sda.1 > crate::route::PIN_MAX {
            return Err(RouteError::PinDoesNotExist(sda.1));
        }
        let scl_valor = route_value(1, scl.1)?;
        let sda_valor = route_value(1, sda.1)?;

        // The pin mode first: open-drain, with the number the manual gives.
        for pino in [scl.1, sda.1] {
            let desloc = 4 * u32::from(pino);
            // SAFETY: `bits()` touches one 4-bit `MODE` field. The mask keeps the other seven pins of the register and
            // the value is one of the numbers the manual gives (`route::PinMode`), never something computed.
            self.dp.gpio_ns.portb_model().modify(|r, w| unsafe {
                let limpo = r.bits() & !(0xF << desloc);
                w.bits(limpo | (u32::from(mode.value()) << desloc))
            });
        }

        // Then the route, then the enable.
        self.dp
            .gpio_ns
            // SAFETY: the value comes from `route::route_value`, which bounds-checks port and pin and places them in
            // the fields the manual defines (`PORT` [1:0], `PIN` [19:16]); no other bit of the register is set.
            .i2c0_sclroute()
            .write(|w| unsafe { w.bits(scl_valor) });
        self.dp
            .gpio_ns
            // SAFETY: as above -- the same bounds-checked `route_value`, for the SDA field.
            .i2c0_sdaroute()
            .write(|w| unsafe { w.bits(sda_valor) });
        self.dp
            .gpio_ns
            .i2c0_routeen()
            .modify(|_, w| w.sclpen().set_bit().sdapen().set_bit());
        Ok(())
    }

    /// A bit-banged I2C master on the two pins the caller names.
    ///
    /// Bit-banged on purpose: the on-chip I2C0 master on this die cannot complete a read
    /// that follows a write. See `docs/04-reference/I2C0-READ-DEFECT.md`.
    pub fn i2c_on(&self, bus: crate::bus::Bus) -> crate::bus::BitBangI2c<'_> {
        crate::bus::BitBangI2c::on(&self.dp.gpio_s, bus)
    }

    /// Give the odd CD bus to `ADC0`, which is what an odd pin needs to reach the converter.
    ///
    /// Measured twice, in two places: 2026-11-17 without this write the microphone's converter delivers a flat zero
    /// (`Microphone::level` reports `rms=2048`, mid-scale, because the zero is centred), and 2026-11-26 an unallocated
    /// input still "converted" — it returned 0 and raised `IADC.IF.PORTALLOCERR` (bit 13) — which is a wrong answer
    /// nobody would notice without reading the flag.
    ///
    /// This is one bus and not a per-pin table: it is what this board's odd analogue input (PC9) needs, and the HAL's
    /// `adc` driver refuses to guess about any other pin (`cores::adc::bus_for`).
    pub fn allocate_odd_cd_bus(&self) {
        self.dp
            .gpio_s
            .cdbusalloc()
            // SAFETY: `CDODD0` is a one-bit allocate field; 1 is the only value written, and giving the odd CD bus to
            // IADC0 is what PC9 needs.
            .modify(|_r, w| unsafe { w.cdodd0().bits(1) });
    }
}
