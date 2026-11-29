//! The DMA transfer contract, on its own page: a declared public trait gets its own file under the module-shape
//! rule in `src/README.md`, with the implementations that make the integer types transferable next to it.

use super::types::TransferSize;

/// Trait for types that can be transferred via DMA
///
/// This trait defines types that have a valid DMA transfer size.
pub trait TransferElement: Sized {
    /// The DMA transfer size for this type
    const SIZE: TransferSize;
}

impl TransferElement for u8 {
    const SIZE: TransferSize = TransferSize::Byte;
}

impl TransferElement for i8 {
    const SIZE: TransferSize = TransferSize::Byte;
}

impl TransferElement for u16 {
    const SIZE: TransferSize = TransferSize::Halfword;
}

impl TransferElement for i16 {
    const SIZE: TransferSize = TransferSize::Halfword;
}

impl TransferElement for u32 {
    const SIZE: TransferSize = TransferSize::Word;
}

impl TransferElement for i32 {
    const SIZE: TransferSize = TransferSize::Word;
}
