//! usart: USART0 as a serial port, with the receive problems reported instead of swallowed.
//!
//! ## What it is
//!
//! The classic USART, driven as an asynchronous serial port: `Config` carries the baud rate, `DataBits`, `Parity` and
//! `StopBits`, `new` and `new_at` build the driver on the pins a board names, and `read_byte` and `write_byte` move one
//! frame at a time. `flush` waits for the transmitter to drain.
//!
//! ## What it guarantees
//!
//! A receive problem is a value, not a silence: `rx_errors`, `rx_flags` and `last_rx_problem` say what the hardware saw,
//! and `overran` says that a byte was lost because the previous one was not read in time. `flush_receiver` empties a
//! receiver that holds stale bytes from before the driver was built, which is how a first read stops returning noise.
//!
//! ## What it does not do
//!
//! It does not buffer: the receiver holds one frame, and a product that cannot read it before the next one arrives loses
//! data and is told so by `overran`, not protected from it. It does not do flow control, and it does not run
//! synchronously -- that is `spi`, on the same silicon. `set_internal_loopback` closes the loop inside the block for a
//! test, and a loopback left on makes the pins silent.
//!
//! ## The registers it touches
//!
//! The USART0 block in the generated peripheral layer -- control, frame, clock divider, status and the interrupt flags --
//! plus `CMU_CLKEN0`.

mod traits;
mod types;

pub use crate::cores::usart::RxProblem;
pub use types::{Config, DataBits, Error, Parity, StopBits};

use crate::clock::FrozenClocks;
use crate::cores::usart::rx_problem;
use efr32mg2x_pac as pac;

/// USART0 peripheral
pub struct Usart0 {
    pub(crate) usart: pac::Usart0S,
    /// How many bytes were refused because the receiver said the frame was broken.
    ///
    /// A refused byte is not an error the caller can handle -- there is nothing to hand it -- so it is counted instead,
    /// and an instrument prints the count next to the byte count. A link that reports bytes and refuses some of them is a
    /// link with a problem, and the two numbers together say so; either alone can look like a working link.
    rx_errors: u32,
    /// Whether a byte has been written since the last completed flush.
    ///
    /// `STATUS.TXC` means "the transmission finished", and it is **clear after reset** (`STATUS` reads `0x2040`). A
    /// `flush` that only looked at `TXC` therefore reported `Timeout` on a port that had never transmitted anything --
    /// a defect introduced with the bound on 2026-11-28 and found by an outside review the same evening. Asking
    /// "is there anything pending" first is the correct question; `TXC` alone answers a different one.
    tx_pending: bool,
    /// Why the last one was refused, so a record can say `ferr` instead of leaving a reader to guess.
    last_rx_problem: Option<RxProblem>,
}

/// How many spin iterations a transmitting wait may take before it is a `Timeout`.
///
/// At the clocks this crate offers (19 or 39 MHz) two million iterations is roughly 50 to 100 ms, and one byte at
/// 115 200 baud takes 87 us -- a margin of some six hundred. The number is deliberately generous: it exists to turn a
/// hang into an error, not to police the baud rate. It is counted rather than timed because timing would need the
/// SysTick, and the delay driver now holds the only one in the program.
pub(crate) const TX_SPINS: u32 = 2_000_000;

impl Usart0 {
    /// Create a new USART0 instance
    ///
    /// Takes ownership of the USART0_S peripheral and configures it according
    /// to the provided configuration. Requires clock information for accurate
    /// baud rate calculation.
    ///
    /// # Arguments
    ///
    /// * `usart` - USART0_S peripheral from PAC
    /// * `config` - USART configuration (baud rate, data bits, parity, stop bits)
    /// * `clocks` - Frozen clock configuration for baud rate calculation
    ///
    /// # Example
    ///
    /// ```no_run
    /// let config = Config::new(115200)
    ///     .data_bits(DataBits::Eight)
    ///     .parity(Parity::None)
    ///     .stop_bits(StopBits::One);
    ///
    /// let usart = Usart0::new(dp.USART0_S, config, &clocks);
    /// ```
    pub fn new(usart: pac::Usart0S, config: Config, clocks: &FrozenClocks) -> Result<Self, Error> {
        // Enable USART0 clock in CMU using safe accessor
        // Typed accessor, not a bit number. The previous code set bit 1 and commented it "USART0 clock enable";
        // `CLKEN0` bit 1 is `LDMAXBAR` and USART0 is bit 9 (both read from the generated PAC's field documentation), so
        // the peripheral was never clocked and the bus it needs was. With the accessor the bit cannot drift from the
        // name.
        clocks.enable_peripheral_clock(|cmu| {
            cmu.clken0().modify(|_r, w| w.usart0().set_bit());
        });
        Self::new_at(usart, config, clocks.pclk().into())
    }

    /// The same driver, built from a peripheral clock in hertz instead of a `FrozenClocks`.
    ///
    /// `FrozenClocks` owns the CMU, and the `Board` owns the CMU inside `Peripherals` — so a caller that already
    /// took the board can never build one. That is the same knot `Board::i2c0` unties by taking a `Hertz`, and the
    /// baud divider only needs one number: PCLK. On this part PCLK = HFCLK (the clock tree sets it so, and nothing in
    /// this crate touches the prescaler), which the board tracks as `sysclk_hz`.
    ///
    /// The caller must have enabled `CMU_CLKEN0.USART0`; `Board::usart0` does.
    pub fn new_at(usart: pac::Usart0S, config: Config, pclk_hz: u32) -> Result<Self, Error> {
        // Enable USART peripheral
        usart.en().write(|w| w.en().set_bit());

        // Configure frame format
        usart.frame().write(|w| {
            // Set data bits
            let databits = match config.data_bits {
                DataBits::Eight => 5, // FRAME.DATABITS = 5 means 8 bits
                DataBits::Nine => 6,  // FRAME.DATABITS = 6 means 9 bits
            };
            // SAFETY: `DATABITS` is written with its encoded value (`5` for eight bits, `6` for nine, as the manual defines)
            // and the value comes from the `DataBits` enum, never from a caller's number.
            unsafe { w.databits().bits(databits) };

            // Set parity
            match config.parity {
                Parity::None => w.parity().none(),
                Parity::Even => w.parity().even(),
                Parity::Odd => w.parity().odd(),
            };

            // Set stop bits
            match config.stop_bits {
                StopBits::One => w.stopbits().one(),
                StopBits::Two => w.stopbits().two(),
            }
        });

        // The divider comes from `efr32mg2x-usart-core`, where it is measured on the host. The expression that used to be
        // here multiplied in `u32`: at 19 MHz `256 * 19 000 000` is 4 864 000 000, which wraps, and the value written to
        // `DIV` was 52 where the correct divider is 2382 -- a console at the wrong speed and no error anywhere.
        let pclk: u32 = pclk_hz;
        let oversample = 16;
        let clkdiv = match crate::cores::usart::clkdiv(pclk, config.baudrate, oversample) {
            Ok(div) => div,
            Err(_) => {
                // A rate this clock cannot produce is refused rather than programmed as a wrapped number.
                return Err(crate::usart::Error::InvalidBaudrate);
            }
        };
        // SAFETY: `DIV` is 16 bits and `clkdiv` comes from `cores::usart::clkdiv`, which multiplies in `u64` and refuses a
        // rate it cannot represent. The wrap that wrote 52 where 2382 belongs is exactly what this replaced.
        usart.clkdiv().write(|w| unsafe { w.div().bits(clkdiv) });

        // Enable TX and RX
        usart.cmd().write(|w| {
            w.txen().set_bit();
            w.rxen().set_bit()
        });

        Ok(Self {
            usart,
            tx_pending: false,
            rx_errors: 0,
            last_rx_problem: None,
        })
    }

    /// Write a single byte (blocking)
    ///
    /// Waits until the TX buffer has space, then writes the byte.
    ///
    /// # Hardware Operation
    ///
    /// 1. Polls STATUS.TXBL (TX buffer level) until set
    /// 2. Writes byte to TXDATA register
    ///
    /// # Example
    ///
    /// ```no_run
    /// usart.write_byte(b'A');
    /// ```
    pub fn write_byte(&mut self, byte: u8) -> Result<(), Error> {
        // Wait for TX buffer to be ready, with a limit. `spin` is counted, not timed: a timeout measured in time would
        // depend on the SysTick, and the delay driver now holds the only tick in the program.
        let mut spins = 0u32;
        while !self.usart.status().read().txbl().bit_is_set() {
            if spins >= TX_SPINS {
                return Err(Error::Timeout);
            }
            spins += 1;
            core::hint::spin_loop();
        }

        // Write byte to TXDATA
        self.usart
            .txdata()
            // SAFETY: `TXDATA` holds the frame; `byte` is a `u8` and the frame is 8 or 9 bits wide, so the value fits.
            .write(|w| unsafe { w.txdata().bits(byte) });
        self.tx_pending = true;
        Ok(())
    }

    /// Read a single byte (non-blocking)
    ///
    /// Returns `Some(byte)` if data is available, `None` otherwise.
    ///
    /// # Hardware Operation
    ///
    /// 1. Checks STATUS.RXDATAV (RX data valid) flag
    /// 2. If set, reads byte from RXDATA register
    ///
    /// # Example
    ///
    /// ```no_run
    /// if let Some(byte) = usart.read_byte() {
    ///     // Process received byte
    /// }
    /// ```
    /// Read a byte, and say whether the frame it arrived in can be believed.
    ///
    /// The byte is **always consumed**: the receiver only advances when `RXDATA` is read, so refusing to read a broken
    /// frame stalls every byte behind it. What the caller gets is the byte *and* the verdict, which is why this returns
    /// `Result` inside the `Option`: `None` means nothing had arrived, `Some(Err(..))` means something arrived and the
    /// hardware said the frame was broken. Dropping it is the caller's decision, and the right one for most callers -- but
    /// it has to be a decision, not a side effect of the driver keeping the byte to itself.
    ///
    /// Measured on the part, 2026-11-25: the error flags in `IF` do **not** clear by writing one to them through the
    /// secure instance this board hands out (`pre=1f cleared=1f post=1f`), so a driver that refused and expected the next
    /// byte to be clean would refuse for the rest of the program's life. Reporting instead of swallowing is what keeps the
    /// receiver alive.
    pub fn read_byte(&mut self) -> Option<Result<u8, RxProblem>> {
        if !self.usart.status().read().rxdatav().bit_is_set() {
            return None;
        }

        // `RXDATAX` rather than `RXDATA`: it pops the byte *and* carries that byte's own parity and framing error bits
        // (bit 14 and bit 15). Reading `RXDATA` throws those away, and reading the `IF` flags instead was this driver's
        // first mistake -- they are interrupt-level latches, they do not clear on this part by any of the six mechanisms
        // measured on 2026-11-25, and using them made every byte after one glitch look broken.
        let word = self.usart.rxdatax().read();
        let byte = word.rxdata().bits() as u8;

        let problem = if word.ferr().bit_is_set() {
            Some(RxProblem::Framing)
        } else if word.perr().bit_is_set() {
            Some(RxProblem::Parity)
        } else {
            None
        };

        match problem {
            Some(problem) => {
                self.rx_errors = self.rx_errors.saturating_add(1);
                self.last_rx_problem = Some(problem);
                Some(Err(problem))
            }
            None => Some(Ok(byte)),
        }
    }

    /// Connect the receiver to this peripheral's own transmitter, inside the part.
    ///
    /// The cheat that makes a link provable with one board: the receiver sees the transmitter past the pads, so a byte
    /// written comes back with a valid frame. A **self-test**, not a substitute for a second machine -- it proves the
    /// shifter, the frame format and the read path, and proves nothing about the pad or the level on it.
    pub fn set_internal_loopback(&mut self, on: bool) {
        self.usart.ctrl().modify(|_, w| w.loopbk().bit(on));
    }

    /// Whether the receiver has **ever** overrun since it was configured.
    ///
    /// `IF.RXOF` is a latch, not a per-byte condition: measured 2026-11-25, it survives draining the FIFO, a write-1 clear
    /// through both the secure and non-secure windows, a write-zero, an `EN` cycle and `CMD.CLEARRX`. So it is reported as
    /// what it is -- "an overrun happened" -- and never as a verdict about the byte in hand; the per-byte verdict lives in
    /// `RXDATAX`, which is where [`read_byte`](Self::read_byte) reads it.
    #[must_use]
    pub fn overran(&self) -> bool {
        rx_problem(self.rx_flags()) == Some(RxProblem::Overrun)
    }

    /// The receiver's error flags, straight out of `IF`.
    ///
    /// `RXOF` at bit 4, `PERR` at 8, `FERR` at 9. Exposed because whether they clear, and how, is a fact about this part
    /// that has to be measured rather than assumed.
    #[must_use]
    pub fn rx_flags(&self) -> u32 {
        self.usart.if_().read().bits()
    }

    /// Flush the receiver with `CMD.CLEARRX`, which the manual gives as the way to clear its state.
    ///
    /// This is the sequence to reach for when the error flags latch: `IF`'s write-1 clear does not clear them on this part,
    /// and neither does an `EN` cycle (both measured 2026-11-25 by `hal_usart_rx_flags`). `CMD.CLEARRX` is a different
    /// mechanism -- it resets the receiver's state machine rather than a flag -- and any byte still queued is lost, which a
    /// caller has to accept.
    pub fn flush_receiver(&mut self) {
        self.usart.cmd().write(|w| w.clearrx().set_bit());
    }

    /// How many received bytes were refused because their frame was broken.
    ///
    /// Print this next to the byte count: an instrument that shows only the bytes it accepted cannot tell a quiet link
    /// from a link reading noise.
    #[must_use]
    pub fn rx_errors(&self) -> u32 {
        self.rx_errors
    }

    /// Why the last refused byte was refused, if any was.
    ///
    /// A record that prints only a count leaves a reader unable to tell an overrun (bytes are missing, the count is
    /// short) from a framing error (nothing was wired, the "data" was noise).
    #[must_use]
    pub fn last_rx_problem(&self) -> Option<RxProblem> {
        self.last_rx_problem
    }

    /// Write a slice of bytes (blocking)
    ///
    /// Writes all bytes in the slice sequentially.
    ///
    /// # Example
    ///
    /// ```no_run
    /// usart.write(b"Hello, world!\r\n");
    /// ```
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        for &byte in bytes {
            self.write_byte(byte)?;
        }
        Ok(())
    }
    /// The block itself, for an instrument that has to break this crate's rules on purpose.
    ///
    /// This crate's job is to make a second handle impossible. This hands one out anyway, so an instrument can reach a
    /// state the public API cannot -- a transmitter that was never enabled -- without the crate carrying a Cargo
    /// feature whose only purpose is to break itself: a feature merges across the whole dependency tree and nothing can
    /// keep it out of a product build.
    ///
    /// # Safety
    ///
    /// The caller gets the register block while this driver still owns it. Any write can leave the driver's own state
    /// (`tx_pending`, the configuration the constructor wrote) disagreeing with the hardware, and two live handles to
    /// one block is the aliasing this crate exists to prevent. Call it while the driver is idle, keep the borrow
    /// short enough that no driver method runs inside it, and never from a product path.
    #[must_use]
    pub unsafe fn raw_block(&mut self) -> &pac::usart0_s::RegisterBlock {
        &self.usart
    }

    /// Flush the TX buffer (blocking)
    ///
    /// Waits until all transmitted data has been sent (TX complete).
    ///
    /// # Hardware Operation
    ///
    /// Polls STATUS.TXC (TX complete) until set.
    pub fn flush(&mut self) -> Result<(), Error> {
        // Nothing written since the last completed flush: there is no transmission to wait for, and `TXC` is 0 on a
        // fresh port, so looking only at the flag would report a `Timeout` on a healthy bus.
        if !self.tx_pending {
            return Ok(());
        }
        let mut spins = 0u32;
        while !self.usart.status().read().txc().bit_is_set() {
            if spins >= TX_SPINS {
                return Err(Error::Timeout);
            }
            spins += 1;
            core::hint::spin_loop();
        }
        Ok(())
    }
}
