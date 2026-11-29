//! alias: the clear-alias window of a peripheral register block, and why a flag is never cleared through the plain
//! register.
//!
//! ## What it is
//!
//! `clear_window`, which returns a peripheral's register block addressed at `+0x2000`, and `CLEAR_OFFSET`, the number
//! that window sits at.
//!
//! ## What it guarantees
//!
//! Writing 1 through that window **clears** the bit. Every peripheral in this family presents its block four times: the
//! registers themselves, then `+0x1000` (write 1 **sets**), `+0x2000` (write 1 **clears**) and `+0x3000` (write 1
//! **toggles**). The layout is in the vendor's own headers -- `vendor/device/efr32mg24_i2c.h:79-115`, where `IF`,
//! `IF_SET`, `IF_CLR` and `IF_TGL` are separated by `RESERVED1[1007]`, one 0x1000-byte window each -- and the vendor
//! never relies on the plain register: `I2C_IntClear` reaches for `i2c->IF_CLR` (`vendor445/inc/em_i2c.h:295-300`).
//!
//! ## What it does not do
//!
//! It does not check that the block actually has the windows; the `unsafe` contract says the caller holds a peripheral
//! that does, and all of them do on this die. It also does not cover the set and toggle windows: only the clear one is
//! needed, because writing 1 to a plain `IF` is the mistake worth removing -- nine sites in this crate did it and called
//! that clearing, so a flag was set instead of cleared, which is a NACK that never goes away, an overflow that re-fires
//! and a DMA completion that stays pending (found by the 2026-11-17 review, H3).
//!
//! ## The registers it touches
//!
//! The same block, at `+0x2000`. The generated peripheral layer exposes only the base window, so the alias is reached by
//! pointer arithmetic on the block type -- the block is the same type at a fixed offset, which is why the typed
//! accessors keep working there instead of raw register numbers.

/// The register block of a peripheral, addressed through its clear-alias window (`+0x2000`).
///
/// # Safety
///
/// `base` must be the base pointer of a peripheral register block that provides the alias windows. All of them do in
/// this device family, and the caller is always a driver holding that peripheral.
#[inline]
pub unsafe fn clear_window<T>(base: *const T) -> &'static T {
    // SAFETY: the caller guarantees `base` is this peripheral's block; the alias windows are part of the same block,
    // mapped at a fixed offset by the hardware, and are always accessible once the peripheral is.
    unsafe { &*((base as usize + CLEAR_OFFSET) as *const T) }
}

/// Offset of the clear window from the base of a register block.
///
/// One 0x1000-byte window for the registers themselves, then one for each alias: `_SET` at 0x1000, `_CLR` at 0x2000.
pub(crate) const CLEAR_OFFSET: usize = 0x2000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clear_window_is_two_windows_above_the_block() {
        // The number is the whole point of this module, so it gets a check that does not depend on the hardware.
        assert_eq!(CLEAR_OFFSET, 0x2000);
        assert_eq!(CLEAR_OFFSET % 0x1000, 0, "windows are 0x1000 apart");
    }
}
