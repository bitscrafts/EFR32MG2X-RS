//! gpcrc: the general-purpose CRC, used where a checksum has to be the same on both ends.
//!
//! ## What it is
//!
//! A running CRC over bytes, with the polynomial and the seed chosen by the caller. It is what makes a record on flash
//! verifiable after a power cut, and what lets a receiver decide that a frame arrived intact.
//!
//! ## What it guarantees
//!
//! `poly` and `seed` set the two parameters that decide the result, and `update` folds bytes into the running value
//! without resetting it, so a stream can be checksummed in pieces. `reset` returns to the seed, and `result` is the value
//! the hardware holds -- there is one implementation of the arithmetic and it is the silicon's, not a Rust copy that
//! could disagree.
//!
//! ## What it does not do
//!
//! It does not choose a polynomial for you, and it does not say which one an outside tool expects: a CRC that matches
//! nobody is a checksum that rejects every frame, and the parameters are the interface.
//!
//! ## The registers it touches
//!
//! The GPCRC block in the generated peripheral layer -- control, polynomial, init, input data and data -- plus
//! `CMU_CLKEN0`.

use efr32mg2x_pac as pac;

use crate::cores::gpcrc::seed_matters;
pub use crate::cores::gpcrc::CRCPoly;

/// The CRC accelerator.
pub struct Gpcrc {
    regs: pac::GpcrcNs,
    poly: CRCPoly,
}

impl Gpcrc {
    /// Take the accelerator and configure it for one polynomial.
    ///
    /// # Safety
    ///
    /// The caller must own `GPCRC` for the life of this value. `Board::gpcrc` is the only caller that may exist: two
    /// values writing `INPUTDATABYTE` interleave into one nonsense CRC.
    pub(crate) unsafe fn new(regs: pac::GpcrcNs, poly: CRCPoly) -> Self {
        // Enable first: a configuration written to a disabled accelerator is not latched, which is exactly the kind of
        // silent no-op this crate has been bitten by before.
        regs.en().write(|w| w.en().set_bit());

        regs.ctrl().modify(|_, w| {
            match poly {
                CRCPoly::Crc32 => w.polysel().crc32(),
                CRCPoly::Crc16 => w.polysel().crc16(),
            };
            // Byte mode: the input register takes one byte per write, which is what `update` assumes.
            w.bytemode().set_bit();
            // Normal bit and byte order -- the MSB-first convention, spelled out rather than left at reset.
            w.bitreverse().normal();
            w.bytereverse().normal();
            // Auto-init off: the seed is set explicitly below, so a caller cannot inherit the last message's state.
            w.autoinit().clear_bit();
            w
        });

        Self { regs, poly }
    }

    /// Which polynomial this accelerator is configured for.
    #[must_use]
    pub fn poly(&self) -> CRCPoly {
        self.poly
    }

    /// Load a seed into the engine.
    ///
    /// Both writes are required: `INIT` holds the value and `CMD.INIT` moves it into the CRC. Measured: with only the
    /// first, the result is the previous message's CRC continued, which is a plausible-looking number computed over the
    /// wrong bytes.
    pub fn reset(&mut self, seed: u32) {
        // SAFETY: `INIT` is a full-width seed register; every 32-bit value is a valid seed, so there is no invalid
        // pattern to exclude and no other invariant for the caller to hold.
        self.regs.init().write(|w| unsafe { w.init().bits(seed) });
        self.regs.cmd().write(|w| w.init().set_bit());
    }

    /// Feed bytes through the engine.
    pub fn update(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            // SAFETY: `INPUTDATABYTE` is eight bits wide and `byte` is a `u8`, so the value cannot exceed the field.
            self.regs
                .inputdatabyte()
                .write(|w| unsafe { w.inputdatabyte().bits(byte) });
        }
    }

    /// The CRC of everything fed since the last [`Gpcrc::reset`].
    #[must_use]
    pub fn result(&self) -> u32 {
        self.regs.data().read().data().bits()
    }

    /// Reset, feed and read, which is what every caller actually wants.
    pub fn crc(&mut self, seed: u32, bytes: &[u8]) -> u32 {
        self.reset(seed);
        self.update(bytes);
        self.result()
    }

    /// Whether a seed distinction this driver relies on actually reaches the hardware.
    ///
    /// Kept as a method rather than a comment because the first question anyone asks of a CRC driver is "does the seed
    /// work?", and the answer has to come from the part.
    #[must_use]
    pub fn seed_changes_the_result(&mut self) -> bool {
        seed_matters(|seed, data| self.crc(seed, data))
    }
}

impl Drop for Gpcrc {
    fn drop(&mut self) {
        self.regs.en().write(|w| w.en().clear_bit());
    }
}
