//! serial: USART0, EUSART0 and EUSART1, handed out with their pins routed.

use super::*;

use efr32mg2x_pac as pac;

impl Board {
    /// USART0 with its clock enabled, ready for the pins to be routed.
    ///
    /// Route first ([`Board::route_usart0`]) and then build the driver, and note that the other order is not
    /// equivalent: a driver enabled with its pins unrouted drives nothing while looking perfectly alive.
    ///
    /// The clock is passed as a number because `FrozenClocks` owns the CMU and this board owns the CMU — the same
    /// reason [`Board::i2c0`] takes a `Hertz`. PCLK is HFCLK here, and the board is what tracks it.
    pub fn usart0(
        &self,
        config: crate::usart::Config,
    ) -> Result<crate::usart::Usart0, Handout<crate::usart::Error>> {
        self.claim(crate::cores::slots::Slot::Usart0)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken0().modify(|_, w| w.usart0().set_bit());
        // SAFETY: as with I2C0 -- the board owns the PAC tree, and this is the single hand-out of USART0.
        crate::usart::Usart0::new_at(
            unsafe { pac::Usart0S::steal() },
            config,
            self.sysclk_hz.get(),
        )
        .map_err(Handout::Driver)
    }

    /// EUSART0 as an **asynchronous** serial port, with its clock branch and its two pads.
    ///
    /// The EUSART is the same block `spi_on` hands out, in the other mode, so it takes the same slot: a program cannot
    /// have it as SPI and as UART at once, and the claim table is what says so.
    ///
    /// Three things happen here that a caller cannot do for itself without naming the PAC:
    ///
    /// 1. `CMU_CLKEN1.EUSART0`, the bus gate.
    /// 2. `CMU_EUSART0CLKCTRL.CLKSEL = EM01GRPCCLK`, written rather than inherited. The reset value is already this
    ///    branch, but a value nobody set is a value a later change can move without the driver noticing; the baud
    ///    divider is computed against this branch and nothing else.
    /// 3. Nothing about the pads: [`route_eusart0_async`](Self::route_eusart0_async) does that, and it is a separate
    ///    call for the same reason `route_usart0` is -- a driver built before its pins are routed looks alive and drives
    ///    nothing, so the order is the caller's to get right and the doc says which one it is: route first, then build.
    ///
    /// The clock passed to the driver is the board's own `sysclk_hz`: on this part `EM01GRPCCLK` resets to
    /// `HFRCODPLL`, which is the core clock, and `boost` moves the two together.
    pub fn eusart0_async(
        &self,
        config: crate::usart::Config,
    ) -> Result<crate::eusart::Eusart0, Handout<crate::usart::Error>> {
        self.claim(crate::cores::slots::Slot::Spi)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken1().modify(|_, w| w.eusart0().set_bit());
        self.dp
            .cmu_s
            .eusart0clkctrl()
            .modify(|_, w| w.clksel().em01grpcclk());
        // SAFETY: the board owns the PAC tree and this is the single hand-out of EUSART0, through the claim table.
        crate::eusart::Eusart0::new_at(
            unsafe { pac::Eusart0S::steal() },
            config,
            self.sysclk_hz.get(),
        )
        .map_err(Handout::Driver)
    }

    /// EUSART1 as an asynchronous serial port, the second of the two blocks.
    ///
    /// There is no `CMU_EUSART1CLKCTRL` on this part — `EUSART1` is clocked from `EM01GRPCCLK` with no per-peripheral
    /// selector, so the only clock work is the bus gate. That asymmetry with `EUSART0` is why the driver was a concrete
    /// `Eusart0` for so long: the two blocks looked more different than they are.
    ///
    /// No pin is routed. The internal loopback (`CFG0.LOOPBK`) does not need one, and routing a pad the caller did not
    /// ask for is how a driver ends up owning a pin nobody meant to give it. `route_eusart1_async` is deliberately
    /// absent until something needs it.
    pub fn eusart1_async(
        &self,
        config: crate::usart::Config,
    ) -> Result<crate::eusart::Eusart1, Handout<crate::usart::Error>> {
        self.claim(crate::cores::slots::Slot::Eusart1)
            .map_err(Handout::Taken)?;
        self.dp.cmu_s.clken1().modify(|_, w| w.eusart1().set_bit());
        // SAFETY: the board owns the PAC tree, and this is the single hand-out of EUSART1.
        crate::eusart::Eusart1::new_at(
            unsafe { pac::Eusart1S::steal() },
            config,
            self.sysclk_hz.get(),
        )
        .map_err(Handout::Driver)
    }

    /// Route USART0's transmitter and receiver to two pins.
    ///
    /// This is the board's **console** UART: on the XIAO MG24 the pads PA8 (TX) and PA9 (RX) are the ones
    /// wired to the SAMD11 next to the MCU, and the SAMD11 presents them to the host as a serial port. That
    /// makes USART0 the one peripheral in this crate that can be watched from *outside* the board without a
    /// second wire — the host either sees the bytes or it does not.
    ///
    /// The order is the one `route_i2c0` uses, and for the same reason: the pin mode first, then the route,
    /// then the enable. A signal enabled before its pin is driven puts a floating line on the wire.
    ///
    /// The transmitter pin is push-pull and the receiver pin is a plain input; there is no transceiver
    /// direction bit on this part, so telling the two apart is the pin mode's job.
    pub fn route_usart0(
        &self,
        tx: (crate::pin::Port, u8),
        rx: (crate::pin::Port, u8),
    ) -> Result<(), crate::route::RouteError> {
        use crate::route::{port_number, route_value};
        let tx_valor = route_value(port_number(tx.0), tx.1)?;
        let rx_valor = route_value(port_number(rx.0), rx.1)?;

        crate::pin::set_mode(&self.dp.gpio_s, tx.0, tx.1, crate::pin::mode::PUSH_PULL);
        crate::pin::set_mode(&self.dp.gpio_s, rx.0, rx.1, crate::pin::mode::INPUT);

        self.dp
            .gpio_ns
            // SAFETY: `route_value` bounds-checks the pair, so port and pin land in their fields and nothing else is
            // written. The pin mode was set above, which is the half a route register cannot do.
            .usart0_txroute()
            .write(|w| unsafe { w.bits(tx_valor) });
        self.dp
            .gpio_ns
            // SAFETY: as above, for RX.
            .usart0_rxroute()
            .write(|w| unsafe { w.bits(rx_valor) });
        self.dp
            .gpio_ns
            .usart0_routeen()
            .modify(|_, w| w.txpen().set_bit().rxpen().set_bit());
        Ok(())
    }

    /// Route EUSART0's transmitter and receiver to two pads, for the asynchronous mode.
    ///
    /// Same order as every other route in this file: pin mode, then route value, then enable. TX is a push-pull
    /// output; RX is an input with the internal pull-up selected (`INPUT_PULL` plus `DOUT = 1`), so an idle line is a
    /// real high level rather than whatever the pad's capacitance last held.
    pub fn route_eusart0_async(
        &self,
        tx: (crate::pin::Port, u8),
        rx: (crate::pin::Port, u8),
    ) -> Result<(), crate::route::RouteError> {
        use crate::route::{port_number, route_value};
        let tx_valor = route_value(port_number(tx.0), tx.1)?;
        let rx_valor = route_value(port_number(rx.0), rx.1)?;

        crate::pin::set_mode(&self.dp.gpio_s, tx.0, tx.1, crate::pin::mode::PUSH_PULL);
        crate::pin::set_mode(&self.dp.gpio_s, rx.0, rx.1, crate::pin::mode::INPUT_PULL);
        // The pull-up is selected by the output latch, not by the mode alone.
        crate::pin::write_dout(
            &self.dp.gpio_s,
            rx.0,
            crate::pin::read_dout(&self.dp.gpio_s, rx.0) | (1 << rx.1),
        );

        self.dp
            .gpio_ns
            // SAFETY: `route_value` bounds-checks the pair, so each field holds exactly the pad the caller named.
            .eusart0_txroute()
            .write(|w| unsafe { w.bits(tx_valor) });
        self.dp
            .gpio_ns
            // SAFETY: as above, for RX.
            .eusart0_rxroute()
            .write(|w| unsafe { w.bits(rx_valor) });
        self.dp
            .gpio_ns
            .eusart0_routeen()
            .modify(|_, w| w.txpen().set_bit().rxpen().set_bit());
        Ok(())
    }

    /// Route EUSART1's transmitter and receiver to two pads.
    ///
    /// Needed for the internal loopback on this block, and that is measured rather than assumed: with `CFG0.LOOPBK`
    /// read back as set (`cfg0=0x00000002`) and both enables read back on (`st=0x00003063`, `RXENS|TXENS`), the receiver
    /// stayed empty until the pads were routed — the loop closes through the pad input path, not inside the shifter.
    /// Both pads have to exist; neither needs anything wired to it.
    pub fn route_eusart1_async(
        &self,
        tx: (crate::pin::Port, u8),
        rx: (crate::pin::Port, u8),
    ) -> Result<(), crate::route::RouteError> {
        use crate::route::{port_number, route_value};
        let tx_valor = route_value(port_number(tx.0), tx.1)?;
        let rx_valor = route_value(port_number(rx.0), rx.1)?;

        crate::pin::set_mode(&self.dp.gpio_s, tx.0, tx.1, crate::pin::mode::PUSH_PULL);
        crate::pin::set_mode(&self.dp.gpio_s, rx.0, rx.1, crate::pin::mode::INPUT_PULL);
        crate::pin::write_dout(
            &self.dp.gpio_s,
            rx.0,
            crate::pin::read_dout(&self.dp.gpio_s, rx.0) | (1 << rx.1),
        );

        self.dp
            .gpio_ns
            // SAFETY: `route_value` bounds-checks the pair, so each field holds exactly the pad the caller named.
            .eusart1_txroute()
            .write(|w| unsafe { w.bits(tx_valor) });
        self.dp
            .gpio_ns
            // SAFETY: as above, for RX.
            .eusart1_rxroute()
            .write(|w| unsafe { w.bits(rx_valor) });
        self.dp
            .gpio_ns
            .eusart1_routeen()
            .modify(|_, w| w.txpen().set_bit().rxpen().set_bit());
        Ok(())
    }
}
