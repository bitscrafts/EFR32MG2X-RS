//! route: routing a peripheral resource to a physical pin, done as arithmetic that can be tested on the host.
//!
//! ## What it is
//!
//! `route_value`, `port_number`, `PinMode`, `RouteError` and the four field constants (`PORT_SHIFT`, `PORT_MAX`,
//! `PIN_SHIFT`, `PIN_MAX`).
//!
//! ## What it guarantees
//!
//! `route_value` composes the word a route register takes -- `PORT` in bits \[1:0\] (PA = 0 to PD = 3), `PIN` in bits
//! \[19:16\] (0 to 15) -- and **refuses** a pair that cannot exist instead of masking it: silently turning port 5 into
//! port 1 would route the signal to a pin the caller did not ask for, and the wire would stay silent while the register
//! looked plausible. The reference manual's worked example is a host test: I2C0's SDA on PB03 is `0x0003_0001` (RM page
//! 816), with PA00 as all zeroes and PD15 as `0x000F_0003` either side of it.
//!
//! `PinMode` carries only numbers read out of the manual -- open-drain is 8, open-drain with pull-up 10, with filter 11,
//! input 1, push-pull 4 -- and a test refuses two variants sharing a number, because a wrong number here drives a pin
//! the wrong way and the symptom is a bus that almost works.
//!
//! ## What it does not do
//!
//! It does not write the registers: that is the driver's job and needs the part. It does not enable the resource's
//! `ROUTEEN` bit either, and the order matters -- a peripheral works perfectly while reaching no pin at all until the
//! signal is pointed at a port and a pin *and* then enabled, which is the defect `i2c`, `usart` and `spi` used to have.
//! It does not configure the pad for the resource (open-drain for an I2C line), and it does not offer `MODEn` values
//! that were never read from the manual: the table has many entries and a guessed one is not added.
//!
//! ## The registers it touches
//!
//! None here -- this file is the arithmetic, and it runs on the host. The words it builds go into `GPIO_<PERIPH>_*ROUTE`
//! and the enable lands in `GPIO_<PERIPH>_ROUTEEN`, and the pad's mode in `GPIO_Px_MODEL`/`MODEH`; all three live on the
//! GPIO block and not on the peripheral, which is why looking for `i2c0_ns/route.rs` finds nothing.

/// `PORT` occupies bits \[1:0\] of a route register: PA = 0, PB = 1, PC = 2, PD = 3.
pub const PORT_SHIFT: u32 = 0;
/// Two bits, so four ports -- and a port number above three must be refused, not masked.
pub const PORT_MAX: u8 = 3;
/// `PIN` occupies bits \[19:16\]: pin 0 to 15 of the chosen port.
pub const PIN_SHIFT: u32 = 16;
/// Four bits, so pins 0 to 15.
pub const PIN_MAX: u8 = 15;

/// A port/pin pair that cannot exist on this part.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum RouteError {
    /// The part has ports PA to PD; anything above is a typo, not a fourth bit.
    PortDoesNotExist(u8),
    /// A port has sixteen pins; a sixteenth pin is a typo.
    PinDoesNotExist(u8),
}

/// How a pin is driven.
///
/// Only the modes whose numbering was read out of the reference manual are here. The manual's
/// `GPIO_Px_MODEL.MODEn` table has many entries and the rest were not measured, so they are not
/// invented: a wrong number here drives a pin the wrong way, and the symptom is a bus that almost
/// works. Add a variant when its number comes from the manual, not from a guess.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum PinMode {
    /// Open-drain output, no pull-up of its own -- an I2C line with external pull-ups. Manual: 8.
    OpenDrain,
    /// Open-drain with the pin's own pull-up -- an I2C line on a board that has none. Manual: 10.
    OpenDrainPullUp,
    /// Open-drain with filter and pull-up. Manual: 11.
    OpenDrainPullUpFilter,
    /// Input enabled, no pull, no filter — an SPI MISO or a UART RX that the other end drives.
    /// Manual: 1 (`INPUT`), and the pull stays off because `DOUT` is left clear.
    Input,
    /// Push-pull output — an SPI clock, MOSI, or a UART TX. Manual: 4.
    PushPull,
}

impl PinMode {
    /// The value for `MODEn`, as the manual numbers it.
    pub fn value(self) -> u8 {
        match self {
            PinMode::OpenDrain => 8,
            PinMode::OpenDrainPullUp => 10,
            PinMode::OpenDrainPullUpFilter => 11,
            PinMode::Input => 1,
            PinMode::PushPull => 4,
        }
    }
}

/// The number a port takes in a route register: PA = 0, PB = 1, PC = 2, PD = 3.
///
/// The same two bits as [`PORT_SHIFT`], spelled so that a caller can pass a `Port` instead of a bare
/// number and cannot confuse "port C" with "pin C".
pub fn port_number(port: crate::pin::Port) -> u8 {
    match port {
        crate::pin::Port::A => 0,
        crate::pin::Port::B => 1,
        crate::pin::Port::C => 2,
        crate::pin::Port::D => 3,
    }
}

/// The value to write into a route register for `port`/`pin`.
///
/// Returns an error rather than masking: silently turning port 5 into port 1 would route the signal
/// to a different pin than the caller asked for, and the wire would stay silent while the register
/// looked plausible.
pub fn route_value(port: u8, pin: u8) -> Result<u32, RouteError> {
    if port > PORT_MAX {
        return Err(RouteError::PortDoesNotExist(port));
    }
    if pin > PIN_MAX {
        return Err(RouteError::PinDoesNotExist(pin));
    }
    Ok((u32::from(port) << PORT_SHIFT) | (u32::from(pin) << PIN_SHIFT))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example from the reference manual, page 816: I2C0 SDA on PB03.
    #[test]
    fn the_manual_example_is_reproduced() {
        assert_eq!(route_value(1, 3).unwrap(), 0x0003_0001);
    }

    #[test]
    fn pa00_is_all_zeroes() {
        assert_eq!(route_value(0, 0).unwrap(), 0);
    }

    #[test]
    fn the_last_port_and_pin_land_in_their_fields() {
        // PD15: port 3 in [1:0], pin 15 in [19:16].
        assert_eq!(route_value(3, 15).unwrap(), 0x000F_0003);
    }

    #[test]
    fn a_port_that_does_not_exist_is_refused() {
        assert_eq!(route_value(4, 0), Err(RouteError::PortDoesNotExist(4)));
    }

    #[test]
    fn a_pin_that_does_not_exist_is_refused() {
        assert_eq!(route_value(0, 16), Err(RouteError::PinDoesNotExist(16)));
    }

    /// The near-miss: the largest legal pair must still take the normal path, so the two tests above
    /// are not passing simply because everything is refused.
    #[test]
    fn the_largest_legal_pair_is_accepted() {
        assert!(route_value(PORT_MAX, PIN_MAX).is_ok());
    }

    /// The I2C lines are open-drain, and the manual numbers that mode 8 (10 with pull-up). Recording
    /// the numbers here means the driver cannot drift from the manual silently.
    #[test]
    fn open_drain_is_the_manual_number() {
        assert_eq!(PinMode::OpenDrain.value(), 8);
        assert_eq!(PinMode::OpenDrainPullUp.value(), 10);
    }

    /// A variant added later must not silently take a number another one already uses. Without this,
    /// a typo in the table would look fine and drive the pin wrongly.
    /// The two that an SPI bus needs, and the numbers the PAC's `Mode0` enum gives them.
    #[test]
    fn input_and_push_pull_are_the_manual_numbers() {
        assert_eq!(PinMode::Input.value(), 1);
        assert_eq!(PinMode::PushPull.value(), 4);
    }

    /// A port is a number in the route register, and the four ports are 0 to 3 in order.
    #[test]
    fn ports_are_numbered_in_order() {
        use crate::pin::Port;
        assert_eq!(port_number(Port::A), 0);
        assert_eq!(port_number(Port::B), 1);
        assert_eq!(port_number(Port::C), 2);
        assert_eq!(port_number(Port::D), 3);
    }

    #[test]
    fn no_two_modes_share_a_number() {
        let modos = [
            PinMode::OpenDrain,
            PinMode::OpenDrainPullUp,
            PinMode::OpenDrainPullUpFilter,
            PinMode::Input,
            PinMode::PushPull,
        ];
        for (i, a) in modos.iter().enumerate() {
            for b in &modos[i + 1..] {
                assert_ne!(a.value(), b.value(), "{a:?} and {b:?} share a value");
            }
        }
    }
}

impl core::fmt::Display for RouteError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::PortDoesNotExist(..) => "route: port does not exist",
            Self::PinDoesNotExist(..) => "route: pin does not exist",
        })
    }
}
