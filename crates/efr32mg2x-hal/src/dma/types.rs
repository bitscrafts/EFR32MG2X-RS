//! dma: the transfer size, the request sources and the failures of a DMA transfer.
//!
//! ## What is here and why it is not in `mod.rs`
//!
//! `TransferSize`, `PeripheralRequest` and `DmaError`. The crossbar numbers live with the request they belong to, so a source is not described in one place and encoded in another.
//!
//! ## What the types mean
//!
//! `TransferSize` is `Byte`, `Halfword` or `Word`. `PeripheralRequest` names the sources the driver can wire -- `IadcSingle`, `IadcScan`, `Usart0Rx`, `Usart0Tx` -- and `to_xbar_config` gives the `(SOURCESEL, SIGSEL)` pair for `LDMAXBAR`. `DmaError` is `InvalidLength`, `Busy`, `Timeout`, `Unsupported` and `InvalidAddress`.
//!
//! ## What a caller may assume
//!
//! A length of 0, or one above 2047, or slices of different lengths, is `InvalidLength`; a channel that is already running is `Busy`. A request source outside the list is not expressible, so it cannot be mis-wired.

/// DMA Transfer Size
///
/// Specifies the unit size for each DMA transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TransferSize {
    /// 8-bit byte transfers
    Byte = 0,
    /// 16-bit halfword transfers
    Halfword = 1,
    /// 32-bit word transfers
    Word = 2,
}

/// DMA Error Types
///
/// Errors that can occur during DMA operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DmaError {
    /// Source and destination slices have different lengths, or length is invalid (0 or >2047)
    InvalidLength,
    /// Channel is already busy with another transfer
    Busy,
    /// Transfer did not complete within timeout period
    Timeout,
    /// Operation not supported (e.g., channel number >0 in Phase 1)
    Unsupported,
    /// Invalid buffer address or alignment
    InvalidAddress,
}

/// Peripheral DMA Request Source
///
/// Defines which peripheral can trigger DMA transfers.
/// These values map to LDMAXBAR SOURCESEL/SIGSEL fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PeripheralRequest {
    /// No peripheral request (software triggered only)
    None = 0,

    /// IADC Single conversion complete
    /// SOURCESEL = 0x30 (IADC0), SIGSEL = 0 (IADC_SINGLE)
    IadcSingle = 1,

    /// IADC Scan conversion complete
    /// SOURCESEL = 0x30 (IADC0), SIGSEL = 1 (IADC_SCAN)
    IadcScan = 2,

    /// USART0 RX Data Valid
    /// SOURCESEL = 0x0C (USART0), SIGSEL = 0 (RXDATAV)
    Usart0Rx = 3,

    /// USART0 TX Buffer Level
    /// SOURCESEL = 0x0C (USART0), SIGSEL = 1 (TXBL)
    Usart0Tx = 4,
}

impl PeripheralRequest {
    /// Returns (SOURCESEL, SIGSEL) for LDMAXBAR configuration
    pub(crate) fn to_xbar_config(self) -> (u8, u8) {
        match self {
            PeripheralRequest::None => (0, 0),
            PeripheralRequest::IadcSingle => (0x30, 0),
            PeripheralRequest::IadcScan => (0x30, 1),
            PeripheralRequest::Usart0Rx => (0x0C, 0),
            PeripheralRequest::Usart0Tx => (0x0C, 1),
        }
    }
}

impl core::fmt::Display for DmaError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::InvalidLength => "dma: invalid length",
            Self::Busy => "dma: busy",
            Self::Timeout => "dma: timeout",
            Self::Unsupported => "dma: unsupported",
            Self::InvalidAddress => "dma: invalid address",
        })
    }
}
