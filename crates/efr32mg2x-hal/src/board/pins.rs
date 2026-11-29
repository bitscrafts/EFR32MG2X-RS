//! pins: the board's own pins as outputs, as inputs, and as edge counters.

use super::*;

impl Board {
    /// A push-pull output on the pin the caller names.
    pub fn output_on(
        &self,
        port: crate::pin::Port,
        pin: u8,
        active_low: bool,
    ) -> Result<crate::pin::Output<'_>, crate::cores::slots::PinBusy> {
        let mut table = self.pins.get();
        let output = crate::pin::Output::new(&self.dp.gpio_s, &mut table, port, pin, active_low)?;
        self.pins.set(table);
        Ok(output)
    }

    /// An input with the internal pull-up on the pin the caller names.
    pub fn input_on(
        &self,
        port: crate::pin::Port,
        pin: u8,
    ) -> Result<crate::pin::Input<'_>, crate::cores::slots::PinBusy> {
        let mut table = self.pins.get();
        let input = crate::pin::Input::with_pull_up(&self.dp.gpio_s, &mut table, port, pin)?;
        self.pins.set(table);
        Ok(input)
    }

    /// Point an external-interrupt channel at `port`/`pin` and have it react to the edges named.
    ///
    /// The channel number is the pin number: on this part an external interrupt can only watch within its own group
    /// of four pins (`(channel & ~3) == (pin & ~3)`, the constraint emlib encodes in `GPIO_INTNO_PIN_VALID`), so
    /// binding `channel = pin` is the one choice that is always legal. The returned handle reports and clears the
    /// channel's sticky flag; the channel number is also the `SIGSEL` the PRS needs for `Source::GpioPin`.
    ///
    /// The pin keeps whatever mode it was configured with. `input_on` + `set_pull_up` is enough for a probe with no
    /// jumper wire, because the pull resistor slews the pad on a pin with nothing attached.
    pub fn watch_edges(
        &self,
        port: crate::pin::Port,
        pin: u8,
        rising: bool,
        falling: bool,
    ) -> Result<crate::pin::EdgeWatch<'_>, crate::pin::PinError> {
        crate::pin::EdgeWatch::bind(&self.dp.gpio_s, port, pin, rising, falling)
    }

    /// The same channel as [`Self::watch_edges`], with its edges counted in the GPIO interrupt handler.
    ///
    /// The caller installs `GPIO_ODD_IRQHandler` and `GPIO_EVEN_IRQHandler`, each one calling
    /// [`crate::extint::service`] with its parity, and arms the returned counter. Nothing polls the flag: the count is
    /// what the vector delivered. See [`crate::extint`] for the two-handler contract.
    pub fn count_edges(
        &self,
        port: crate::pin::Port,
        pin: u8,
        rising: bool,
        falling: bool,
    ) -> Result<crate::extint::EdgeCounter<'_>, crate::pin::PinError> {
        Ok(crate::extint::EdgeCounter::new(
            crate::pin::EdgeWatch::bind(&self.dp.gpio_s, port, pin, rising, falling)?,
        ))
    }
}
