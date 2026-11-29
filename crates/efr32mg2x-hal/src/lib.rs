#![doc = include_str!("../docs/crate-doc.md")]
#![no_std]
#![deny(missing_docs)]

//! Hardware Abstraction Layer for EFR32MG24 microcontrollers
//!
//! This crate provides high-level, safe abstractions over EFR32MG24 peripherals
//! with full embedded-hal v1.0 trait implementations.
//!
//! # Target Hardware
//!
//! Primary development target: **Seeed Studio XIAO MG24 Sense**
//! - Chip: EFR32MG24B220F1536IM48-B
//! - Core: ARM Cortex-M33 @ 78 MHz
//! - Memory: 1536 KB Flash, 256 KB RAM
//! - Radio: 2.4 GHz (Matter, Thread, Zigbee, BLE 5.3)
//!
//! # Status
//!
//! A **minimal working version**: every peripheral family that has a driver is exercised by an example, and the
//! examples that make a claim carry a record read back off the board. What is proven and what is not is written where
//! the evidence lives — the crate `README.md` next to this one — and the assessment that would precede a publication
//! is `docs/04-reference/HAL-MATURITY-2026-11-25.md` in the repository.
//!
//! - **Proven on the part**: GPIO and routing, GPIO external interrupts on both vectors, delays, the bit-banged bus,
//!   I2C master (blocking and async), LDMA (including chained descriptors), TIMER and the SYSRTC compare channel, WDOG, EMU voltage scaling, the IADC
//!   with the analogue microphone, the IMU over I2C, and the HFXO (39 MHz, with a 1000 ms delay measured at 1006 ms by
//!   an independent clock).
//! - **Compiled, and waiting for a measured example**: SPI and USART. Both drivers exist and build; neither has been
//!   watched moving a byte on the board yet, and this crate does not claim otherwise.
//! - **Not implemented**: I2C slave mode, SPI slave mode.
//!
//! Two notes that belong with the status rather than in a bug tracker: the `dwt` module is an **instrument**, not a
//! time source — its counter only runs while a debug session is attached, and [`dwt::start`] returns an error when it
//! does not; and `embassy` support lives in its own crate, not here.
//!
//! # Quick Start
//!
//! ```no_run
//! use efr32mg2x_hal::{
//!     clock::{Clocks, ClockConfig, HfxoConfig},
//!     delay::Delay,
//!     pac,
//!     prelude::*,
//! };
//!
//! // Get peripheral singletons
//! let cp = cortex_m::Peripherals::take().unwrap();
//! let dp = pac::Peripherals::take().unwrap();
//!
//! // Configure clocks with XIAO MG24's 39 MHz crystal
//! let clocks = Clocks::new(
//!     dp.cmu_s,
//!     ClockConfig {
//!         hfxo: None,
//!         lfxo: None,
//!     }
//! ).freeze();
//!
//! // Create delay provider
//! let mut delay = Delay::new(cp.SYST, &clocks);
//!
//! loop {
//!     // Your application code here
//!     delay.delay_ms(1000);
//! }
//! ```
//!
//! # Module Organization
//!
//! The list is the crate's own `pub mod` set, in the order a reader needs it, and it is checked: a module that exists and
//! is not here, or a name here that no longer exists, is a documentation defect. Until 2026-11-29 it named two modules
//! that were gone (`gpio`, which is `pin` now, and a `prelude` that never existed) and missed nineteen that do.
//!
//! - [`board`] - the single place where the HAL touches the PAC singleton
//! - [`pin`] - pin-level primitives, the lowest layer above the registers
//! - [`route`] - routing a peripheral resource to a physical pin
//! - [`clock`] - Clock Management Unit (CMU) configuration
//! - [`delay`] - blocking delays using SysTick
//! - [`dwt`] - the cycle counter, as a time base that says when it cannot count
//! - [`alias`] - the clear-alias window of a register block
//! - [`bus`] - transport-agnostic I2C master
//! - [`i2c`] - I2C master mode
//! - [`spi`] - SPI master mode
//! - [`usart`] - USART (Universal Synchronous/Asynchronous Receiver/Transmitter)
//! - [`eusart`] - EUSART0 in asynchronous (UART) mode
//! - [`adc`] - Analog-to-Digital Converter (IADC)
//! - [`acmp`] - `ACMP0`, the analogue comparator
//! - [`dma`] - Direct Memory Access (LDMA) controller
//! - [`timer`] - timer and PWM (TIMER0-4)
//! - [`pwm`] - TIMER0 as a PWM source on any pin
//! - [`letimer`] - `LETIMER0`, the timer that keeps counting while the core is asleep
//! - [`rtc`] - Real-Time Clock (SYSRTC0)
//! - [`sysrtc`] - a tick timer over SYSRTC
//! - [`burtc`] - `BURTC`, the backup counter that keeps time with the rest of the part off
//! - [`sleep`] - entering EM2, and leaving it
//! - [`emu`] - Energy Management Unit (power modes)
//! - [`wdog`] - Watchdog Timer (WDOG0/WDOG1)
//! - [`extint`] - GPIO external interrupts, delivered to the core
//! - [`prs`] - the peripheral reflex system
//! - [`pcnt`] - `PCNT0`, pulses counted by a peripheral
//! - [`gpcrc`] - the general-purpose CRC accelerator
//! - [`aes`] - `RADIOAES`, the on-chip AES engine
//! - [`mvp`] - the on-chip matrix/vector processor
//! - [`record`] - a record in RAM, written the same way by every instrument
//!
//! # Radio/Wireless Features
//!
//! Radio features (BLE, Thread, Zigbee, Matter) are provided by separate protocol
//! stack crates that sit above the HAL layer:
//!
//! - `efr32mg24-bluetooth-sys` - Bluetooth Low Energy 5.3 (BGAPI stack)
//! - `efr32mg24-rail-sys` - Radio Abstraction Interface Layer
//!
//! See those crates for wireless examples and documentation.
//!
//! # Feature Flags
//!
//! - `rt` - Include runtime support (startup code, vector table)

// Re-export the PAC
pub use efr32mg2x_pac as pac;

/// The chip's peripherals, handed out **under this crate's name**.
///
/// This is the chip-level entry point, and it exists because the only other one was the board: a product with its own
/// board, or an RTIC or Embassy application, could not take the peripherals without going through a board crate that
/// knows pads this product does not have. `Peripherals::take()` is the same singleton the PAC exposes -- re-exported
/// rather than wrapped, so there is one owner of the hardware and no second claim to keep in step.
pub use efr32mg2x_pac::Peripherals;

// HAL modules
pub mod acmp;
#[cfg(feature = "defmt")]
mod defmt_impls;

pub mod adc;
pub mod aes;
pub mod alias;
#[cfg(feature = "rt")]
pub use cortex_m_rt::entry;

pub mod board;
pub mod burtc;
pub mod bus;
pub mod clock;
// The pure logic layer is deliberately **not** public: it exists so the arithmetic in every driver can be measured on
// the host, and a caller who reaches into it is using an implementation detail that moves with the drivers. What a
// caller needs from it is re-exported by the driver it belongs to (`sysrtc::is_future`, ...).
mod cores;
pub mod delay;
pub mod dma;
pub mod dwt;
pub mod emu;
pub mod eusart;
pub mod extint;
pub mod gpcrc;
pub mod i2c;
pub mod letimer;
pub mod mvp;
pub mod pcnt;
pub mod pin;
pub mod prs;
pub mod pwm;
pub mod record;
pub mod route;
pub mod rtc;
pub mod sleep;
pub mod spi;
pub mod sysrtc;
pub mod timer;
pub mod usart;
pub mod wdog;

/// Prelude module for convenient imports
///
/// This module re-exports the most commonly used types and traits
/// for easy importing with `use efr32mg2x_hal::prelude::*;`
pub mod prelude {
    /// Re-export embedded-hal delay trait
    pub use embedded_hal::delay::DelayNs as _embedded_hal_delay_DelayNs;

    /// Re-export embedded-hal digital traits
    pub use embedded_hal::digital::InputPin as _embedded_hal_digital_InputPin;
    pub use embedded_hal::digital::OutputPin as _embedded_hal_digital_OutputPin;

    /// Re-export embedded-hal I2C trait
    pub use embedded_hal::i2c::I2c as _embedded_hal_i2c_I2c;

    /// Re-export embedded-hal SPI trait
    pub use embedded_hal::spi::SpiBus as _embedded_hal_spi_SpiBus;
}

#[cfg(test)]
mod error_display_tests {
    /// Every error type a product can meet, named once by its **public** path, so that removing a `Display`
    /// implementation is a compile error rather than a comment nobody reads.
    ///
    /// This exists because a `defmt::Format` implementation was removed from `timer/types.rs` and replaced by a note
    /// saying it had been removed. Nothing failed, so nothing told anyone. A note is not a check; this is.
    #[test]
    fn every_error_type_can_be_printed() {
        fn printable<T: core::fmt::Display>() {}
        printable::<crate::acmp::Error>();
        printable::<crate::adc::Error>();
        printable::<crate::aes::Error>();
        printable::<crate::burtc::Error>();
        printable::<crate::clock::ClockError>();
        printable::<crate::cores::i2c::Error>();
        printable::<crate::dma::DmaError>();
        printable::<crate::dwt::DwtError>();
        printable::<crate::emu::Error>();
        printable::<crate::i2c::Error>();
        printable::<crate::letimer::Error>();
        // `mic::MicError` left with `microphone` for the module BSP: the driver belongs to a part on the module,
        // and the crate that owns the part asserts it. The list below is what the chip crate still owns.
        printable::<crate::mvp::Error>();
        printable::<crate::pcnt::Error>();
        printable::<crate::prs::Error>();
        printable::<crate::route::RouteError>();
        printable::<crate::rtc::Error>();
        // `pcf8563::RtcError` left with the external RTC: an RTC on the expansion base is not a chip type.
        printable::<crate::spi::Error>();
        printable::<crate::timer::Error>();
        printable::<crate::wdog::Error>();
    }

    /// The text is the driver's own words, not a placeholder: a `Display` that prints nothing would pass the check
    /// above and be worth nothing.
    #[test]
    fn the_text_comes_from_the_driver() {
        assert!(text_of(&crate::adc::Error::Timeout).contains("timeout"));
        assert!(text_of(&crate::i2c::Error::Nack)
            .to_ascii_lowercase()
            .contains("nack"));
    }

    fn text_of<T: core::fmt::Display>(value: &T) -> Text {
        use core::fmt::Write as _;
        struct Sink<'a>(&'a mut Text);
        impl core::fmt::Write for Sink<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                self.0 .0.s(s.as_bytes());
                Ok(())
            }
        }
        let mut t = Text(crate::record::Record::<96>::new());
        let _ = write!(Sink(&mut t), "{value}");
        t
    }

    struct Text(crate::record::Record<96>);

    impl Text {
        fn as_str(&self) -> &str {
            core::str::from_utf8(self.0.bytes()).unwrap_or("")
        }

        fn contains(&self, agulha: &str) -> bool {
            self.as_str().contains(agulha)
        }

        fn to_ascii_lowercase(&self) -> Text {
            let mut r = crate::record::Record::<96>::new();
            r.s(self.as_str().to_ascii_lowercase().as_bytes());
            Text(r)
        }
    }
}
