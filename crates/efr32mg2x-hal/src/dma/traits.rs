//! dma: `TransferElement`, the contract that says which integer types DMA may move and at what width.
//!
//! ## What this file is for
//!
//! One trait, `TransferElement`, with a `SIZE` constant, and its implementations for `u8`, `i8`, `u16`, `i16`, `u32` and
//! `i32`. A transfer function is generic over it, so the width of the bus access is taken from the type of the buffer and
//! not passed beside it.
//!
//! ## Why the error type is what it is
//!
//! There is none: the trait carries a constant and cannot fail. A type that has no valid transfer size has no
//! implementation, so a transfer of it does not compile, and that is the check.
//!
//! ## What the implementation does not do
//!
//! It does not cover 64-bit or floating-point types, which have no `TransferSize`, and it does not check alignment or
//! length -- `DmaError::InvalidAddress` and `InvalidLength` do that at the call.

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
