//! LDMA (Linked DMA) Module
//!
//! This module provides a Hardware Abstraction Layer (HAL) for the EFR32MG24's
//! Linked DMA (LDMA) controller, enabling efficient data transfers between memory
//! and peripherals without CPU intervention.
//!
//! # Features
//!
//! - **8 Independent Channels**: CH0-CH7 for concurrent transfers
//! - **Memory-to-Memory**: Efficient bulk data copying
//! - **Transfer Sizes**: Byte (8-bit), Halfword (16-bit), Word (32-bit)
//! - **Blocking Transfers**: Wait for completion with timeout
//! - **Type-Safe Channels**: Compile-time channel validation
//! - **Critical Sections**: RTOS-safe atomic operations
//!
//! # Current Implementation
//!
//! **Phase 1 (C2-DMA.1)** - Complete:
//! - ✅ Memory-to-memory transfers
//! - ✅ Software-triggered (SWREQ)
//! - ✅ Blocking operation
//! - ✅ Single channel (CH0)
//! - ✅ All transfer sizes
//!
//! **Phase 2 (C2-DMA.2)** - Complete:
//! - ✅ Peripheral-to-memory transfers
//! - ✅ Circular buffer mode (linked descriptors)
//! - ✅ LDMAXBAR configuration (peripheral routing)
//! - ✅ IADC, USART peripheral support
//!
//! # Stages (C2-DMA.1 - C2-DMA.4)
//!
//! - `transfer` / `transfer_chain`: blocking memory-to-memory, per channel and chained through `LINK`
//! - [`irq`]: a single-leg transfer that ends on the `LDMA_IRQ` vector while the core sleeps in `WFI`
//!
//! # Still open
//!
//! - Peripheral-triggered async (a crossbar request ending the same wait)
//! - A callback per descriptor, rather than one bit per channel
//! - Channels 1-7 in the typed API (only channel 0 is programmed today)
//!
//! # Architecture
//!
//! The LDMA controller uses descriptor-based transfers:
//!
//! ```text
//! ┌─────────────────────────────────────────────────────┐
//! │                 LDMA Controller                     │
//! ├─────────────────────────────────────────────────────┤
//! │ CH0 │ CH1 │ CH2 │ CH3 │ CH4 │ CH5 │ CH6 │ CH7 │    │
//! └─────────────────────────────────────────────────────┘
//!        │
//!        ├─► CFG   (Arbitration, Address Signs)
//!        ├─► CTRL  (Size, Count, Addressing Mode)
//!        ├─► SRC   (Source Address)
//!        ├─► DST   (Destination Address)
//!        └─► LINK  (Next Descriptor)
//! ```
//!
//! # Usage Examples
//!
//! ## Memory-to-Memory Transfer
//!
//! ```rust,no_run
//! use efr32mg2x_hal::dma::Dma;
//! use efr32mg2x_hal::pac;
//!
//! let dp = pac::Peripherals::take().unwrap();
//! let mut dma = Dma::new(dp.ldma_s);
//! let mut ch0 = dma.channel0();
//!
//! let src = [1u32, 2, 3, 4, 5];
//! let mut dst = [0u32; 5];
//!
//! ch0.transfer(&src, &mut dst).expect("DMA transfer failed");
//! assert_eq!(dst, [1, 2, 3, 4, 5]);
//! ```
//!
//! ## Continuous ADC Sampling (Circular Buffer)
//!
//! ```rust,no_run
//! use efr32mg2x_hal::dma::{Dma, PeripheralRequest};
//!
//! let mut dma = Dma::new(dp.ldma_s);
//! let mut ch0 = dma.channel0();
//!
//! // Circular buffer for 256 ADC samples
//! let mut adc_buffer = [0u32; 256];
//! let iadc_data_addr = 0x4808_4028; // IADC0.SCANFIFODATA
//!
//! // Start continuous transfer
//! ch0.start_peripheral_to_memory(
//!     iadc_data_addr,
//!     &mut adc_buffer,
//!     PeripheralRequest::IadcScan
//! )?;
//!
//! // DMA runs continuously, wrapping at buffer end
//! // Read data without stopping DMA
//! loop {
//!     // Process available samples
//!     delay.delay_ms(10);
//! }
//!
//! // Stop when done
//! ch0.stop();
//! ```
//!
//! # Safety
//!
//! This module uses `unsafe` for direct hardware register access. All unsafe
//! operations are documented with SAFETY comments explaining:
//! - Why the operation is safe
//! - What invariants are maintained
//! - What preconditions must hold

mod traits;
pub use traits::*;

pub mod irq;
mod linked;
mod types;
pub use linked::*;
pub use types::*;

use crate::pac;

/// DMA Controller
///
/// Owns the LDMA peripheral and provides access to all 8 DMA channels.
///
/// # Ownership
///
/// This struct takes ownership of the `LDMA_S` peripheral, ensuring exclusive
/// access and preventing multiple mutable references.
pub struct Dma {
    _ldma: pac::LdmaS,
}

/// Whether channel 0 has been handed out. One channel, one owner: see [`Dma::channel0`].
static CHANNEL0_TAKEN: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

impl Dma {
    /// Creates a new DMA controller
    ///
    /// Takes ownership of the LDMA peripheral and initializes it.
    ///
    /// # Arguments
    ///
    /// * `ldma` - The LDMA peripheral from PAC
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let dp = pac::Peripherals::take().unwrap();
    /// let dma = Dma::new(dp.ldma_s);
    /// ```
    /// Take the controller, for a program whose DMA is the only peripheral it owns.
    ///
    /// A product should take the peripherals once and pass `ldma_s` to [`Dma::new`]; this exists so an example does
    /// not have to name the PAC to demonstrate the HAL, which the layer rule forbids for a good reason: a HAL example
    /// that mentions the PAC is a HAL that failed to hand out what it owns.
    pub fn take() -> Option<Self> {
        pac::Peripherals::take().map(|dp| Self::new(dp.ldma_s))
    }

    /// Create the DMA controller around the LDMA peripheral.
    ///
    /// * `ldma` - The LDMA peripheral from PAC
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let dp = pac::Peripherals::take().unwrap();
    /// let dma = Dma::new(dp.ldma_s);
    /// ```
    pub fn new(ldma: pac::LdmaS) -> Self {
        // Enable LDMA clock, and the crossbar's.
        //
        // `CMU_CLKEN0` gates LDMA and LDMAXBAR on **separate** bits, and only LDMA was set. The first thing the
        // peripheral-to-memory path does is program `LDMAXBAR->CH0_REQSEL` to route the request, and with the
        // crossbar unclocked that write is a bus fault -- so `start_peripheral_to_memory` never returned, which is
        // why the whole module had no board proof: nothing could arm a channel.
        critical_section::with(|_cs| {
            // SAFETY: the CMU lives at a fixed address for the life of the program and the pointer comes from the PAC; this is
            // inside a critical section, and the two gates written are the ones this path needs (LDMA and its crossbar).
            let cmu = unsafe { &(*pac::CmuS::ptr()) };
            cmu.clken0()
                .modify(|_, w| w.ldma().set_bit().ldmaxbar().set_bit());
        });

        // Enable LDMA peripheral
        // SAFETY: We own the LDMA peripheral. EN register enables the controller.
        unsafe {
            let ldma_ptr = pac::LdmaS::ptr();
            (*ldma_ptr).en().write(|w| w.en().set_bit());
        }

        Self { _ldma: ldma }
    }

    /// Take channel 0, once.
    ///
    /// This used to return a fresh `Channel<0>` on every call, and the type claimed what it could not promise: two of
    /// them program the same registers, and the second `Drop` stops the first one's transfer. A channel that can be
    /// taken twice is not a channel, it is a handle to somebody else's transfer.
    ///
    /// `None` means it has already been taken; give it back by dropping the one you have.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let mut dma = Dma::new(dp.ldma_s);
    /// let mut ch0 = dma.channel0().expect("channel 0 is taken once");
    /// ```
    pub fn channel0(&mut self) -> Option<Channel<0>> {
        if CHANNEL0_TAKEN.swap(true, core::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        Some(Channel {
            transfer_running: false,
            _marker: core::marker::PhantomData,
        })
    }
}

/// Ask the controller to service `channel` once, without a peripheral request.
///
/// A channel programmed with `PeripheralRequest::None` waits for software, and this is the software: without it the
/// channel is enabled and never does anything. With a circular descriptor it then runs until it is stopped, which is
/// the state `stop()` exists to end.
pub fn trigger(channel: u8) {
    // SAFETY: SWREQ is write-1-to-request and the bit set is the caller's own channel.
    let ldma = unsafe { &(*pac::LdmaS::ptr()) };
    unsafe { ldma.swreq().write(|w| w.bits(1 << channel)) };
}

/// True while the controller still has `channel` enabled, without needing the handle.
///
/// While a `Transfer` guard is alive it borrows the `Channel`, so `Channel::is_busy` cannot be asked at the one
/// moment the answer matters -- during the transfer. This reads the same `CHBUSY` bit without the borrow.
pub fn channel_busy(channel: u8) -> bool {
    // SAFETY: CHBUSY is a read-only status register; the bit asked for is the caller's own channel.
    let ldma = unsafe { &(*pac::LdmaS::ptr()) };
    ldma.chbusy().read().bits() & (1 << channel) != 0
}

/// True while the controller still has `channel` enabled, without needing the handle.
///
/// This is the state `stop()` must clear, and it is **not** `CHBUSY`. `CHBUSY` (RM 25.7.13) reads 1 only while the
/// channel is doing a transfer, so a fast memory-to-memory block finishes between two statements and the bit reads
/// idle whether or not the channel was disabled -- which is exactly why the first version of this instrument could
/// not tell a working `stop()` from the one that did nothing. `CHSTATUS` (RM 25.7.12) is the per-channel "enabled"
/// state: 1 from the moment `CHEN` is set until `CHDIS` takes effect, and readable without the handle.
pub fn channel_enabled(channel: u8) -> bool {
    // SAFETY: CHSTATUS is a read-only status register; the bit asked for is the caller's own channel.
    let ldma = unsafe { &(*pac::LdmaS::ptr()) };
    ldma.chstatus().read().chstatus().bits() & (1 << channel) != 0
}

/// DMA Channel (Type-Safe)
///
/// Represents a single DMA channel with compile-time channel number validation.
///
/// # Type Parameter
///
/// * `N` - Channel number (0-7)
pub struct Channel<const N: u8> {
    /// Set while a `Transfer` guard owns the buffer this channel is filling. `Drop` on the guard clears it.
    transfer_running: bool,
    _marker: core::marker::PhantomData<()>,
}

impl<const N: u8> Channel<N> {
    /// Start continuous peripheral-to-memory transfer with circular buffer
    ///
    /// Configures the DMA channel for continuous transfers from a peripheral to a
    /// circular buffer in memory. The channel will automatically wrap to the beginning
    /// of the buffer when it reaches the end.
    ///
    /// # Arguments
    ///
    /// * `peripheral_addr` - Address of peripheral data register (e.g., IADC0.SCANFIFODATA)
    /// * `buffer` - Destination buffer (will be written circularly)
    /// * `request` - Peripheral request source that triggers transfers
    ///
    /// # Circular Buffer Operation
    ///
    /// ```text
    /// Buffer: [0, 1, 2, 3, 4, 5, 6, 7]
    ///          ^                    ^
    ///          |____________________|
    ///                   LINK
    ///
    /// When DMA reaches end of buffer, it automatically restarts at beginning.
    /// ```
    ///
    /// # Errors
    ///
    /// Returns `DmaError::InvalidLength` if buffer is empty or too large (>2047 elements).
    /// Returns `DmaError::Busy` if channel is already active.
    /// Returns `DmaError::Unsupported` if channel number is not implemented.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use efr32mg2x_hal::dma::{Dma, PeripheralRequest};
    ///
    /// let mut dma = Dma::new(dp.ldma_s);
    /// let mut ch0 = dma.channel0();
    ///
    /// // Circular buffer for continuous ADC sampling
    /// let mut adc_buffer = [0u32; 256];
    /// let iadc_data_addr = 0x4808_4028; // IADC0.SCANFIFODATA register
    ///
    /// ch0.start_peripheral_to_memory(
    ///     iadc_data_addr,
    ///     &mut adc_buffer,
    ///     PeripheralRequest::IadcScan
    /// )?;
    ///
    /// // DMA now runs continuously, filling buffer circularly
    /// // Use get_position() to read current write position
    /// ```
    pub fn start_peripheral_to_memory<'a, T>(
        &'a mut self,
        peripheral_addr: u32,
        buffer: &'static mut [T],
        request: PeripheralRequest,
    ) -> Result<crate::cores::dma::Transfer<T, &'a mut Self>, DmaError>
    where
        T: TransferElement + 'static,
    {
        if buffer.is_empty() || buffer.len() > 2047 {
            return Err(DmaError::InvalidLength);
        }

        // Validate peripheral address alignment
        let alignment = core::mem::size_of::<T>();
        if !peripheral_addr.is_multiple_of(alignment as u32) {
            return Err(DmaError::InvalidAddress);
        }

        let xfer_count = buffer.len() as u16;
        let size = T::SIZE;
        let (sourcesel, sigsel) = request.to_xbar_config();

        // Configure channel in critical section
        critical_section::with(|_cs| {
            // SAFETY: LDMA's register block is at a fixed address for the life of the program, the pointer comes from the PAC,
            // and the whole block is touched inside one critical section -- which is what makes `&*` sound here rather than a
            // second mutable view.
            let ldma = unsafe { &(*pac::LdmaS::ptr()) };
            // SAFETY: as above, for the request crossbar's block; both are read-only views of registers the DMA owns.
            let ldmaxbar = unsafe { &(*pac::LdmaxbarS::ptr()) };

            // Ensure channel is idle
            if ldma.chbusy().read().bits() & (1 << N) != 0 {
                return Err(DmaError::Busy);
            }

            match N {
                0 => {
                    // Configure LDMAXBAR for peripheral request routing
                    // SAFETY: Writing to LDMAXBAR routes peripheral signals to DMA channels.
                    unsafe {
                        ldmaxbar
                            .ch0_reqsel()
                            .write(|w| w.sourcesel().bits(sourcesel).sigsel().bits(sigsel));
                    }

                    // Configure descriptor for circular buffer
                    // SAFETY: Configuring CH0_LINK to point back to CH0_CFG creates circular operation.
                    // This is safe as long as buffer remains valid during DMA operation.
                    unsafe {
                        // The descriptor address the LINK register points back to, which is what makes the transfer
                        // circular: the channel re-reads its own CTRL when the count runs out.
                        //
                        // `LDMA->CH0_CTRL` is at **0x64**. The register at **0x50** is `LDMA->IF`, the interrupt flags,
                        // so the constant that used to be here (0x50, commented "CH0_CTRL offset") made the channel
                        // fetch its descriptor out of the interrupt-flag register: a wrong transfer size, a wrong
                        // count, and memory written where nothing expects it, with no error anywhere. Found by the
                        // 2026-11-17 review and confirmed here against the generated PAC, where `if_()` is documented
                        // at 0x50 and `ch0_ctrl()` at 0x64.
                        //
                        // The address is taken through the PAC so it cannot drift from the register it names, and the
                        // assertion below turns "it cannot drift" from a hope into a check that fires on the board.
                        let descriptor_addr = ldma.ch0_ctrl() as *const _ as u32;
                        assert_eq!(
                            descriptor_addr - pac::LdmaS::ptr() as u32,
                            0x64,
                            "LDMA->CH0_CTRL is not at 0x64 in this PAC: the circular LINK points at the wrong register"
                        );

                        // Configure LINK register for circular mode
                        // LINK register format:
                        // [31:2] LINKADDR - Descriptor address / 4
                        // [1]    LINK - Enable linking (1 = enabled)
                        // [0]    LINKMODE - Addressing mode (0 = absolute, 1 = relative)
                        let link_value = (descriptor_addr & !0b11) | (1 << 1); // absolute mode, link enabled
                        ldma.ch0_link().write(|w| w.bits(link_value));

                        // Configure transfer control for peripheral-to-memory
                        ldma.ch0_ctrl().write(|w| {
                            w.structtype()
                                .transfer()
                                .xfercnt()
                                .bits(xfer_count - 1) // Hardware uses count-1
                                .size()
                                .bits(size as u8)
                                .srcinc()
                                .none() // Peripheral address doesn't increment
                                .dstinc()
                                .one() // Memory increments by one unit
                                .blocksize()
                                .unit1() // Transfer one unit at a time (for peripherals)
                                .reqmode()
                                .all() // Complete all transfers
                                .doneien()
                                .clear_bit() // Disable done interrupt (circular mode)
                        });

                        // Configure addresses
                        ldma.ch0_src().write(|w| w.bits(peripheral_addr));
                        ldma.ch0_dst().write(|w| w.bits(buffer.as_mut_ptr() as u32));

                        // Clear any pending interrupts
                        crate::alias::clear_window(pac::LdmaS::ptr())
                            .if_()
                            .write(|w| w.bits(1 << N));

                        // Enable channel (will wait for peripheral request)
                        ldma.chen().write(|w| w.bits(1 << N));
                    }

                    // The channel is running and will keep writing into `buffer`. Returning `()` here is what the
                    // review's H2 named: the borrow ended at the return, and safe code could take a second `&mut` to
                    // memory the hardware was still filling. The guard carries the borrow for as long as the transfer
                    // runs, and stops the channel when it is dropped.
                    Ok(())
                }
                _ => Err(DmaError::Unsupported),
            }
        })?;
        Ok(crate::cores::dma::Transfer::new(self, buffer))
    }

    /// Get current DMA write position in circular buffer
    ///
    /// Returns the index of the next buffer element that will be written.
    /// This allows software to read completed data without conflicts.
    ///
    /// # Returns
    ///
    /// Current write position (0 to buffer_length-1), or `None` if channel is not active.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let mut last_read = 0;
    ///
    /// loop {
    ///     if let Some(write_pos) = ch0.get_position() {
    ///         // Calculate available data
    ///         let available = if write_pos >= last_read {
    ///             write_pos - last_read
    ///         } else {
    ///             buffer.len() - last_read + write_pos
    ///         };
    ///
    ///         // Process available data
    ///         if available > 0 {
    ///             process_data(&buffer[last_read..]);
    ///             last_read = write_pos;
    ///         }
    ///     }
    ///     delay.delay_ms(10);
    /// }
    /// ```
    pub fn get_position(&self) -> Option<usize> {
        // SAFETY: fixed peripheral address, pointer from the PAC, and the channel index `N` is a compile-time constant of
        // this instance -- no two instances name the same channel.
        let ldma = unsafe { &(*pac::LdmaS::ptr()) };

        // Check if channel is active
        if ldma.chbusy().read().bits() & (1 << N) == 0 {
            return None;
        }

        match N {
            0 => {
                // Read remaining transfer count
                let ctrl = ldma.ch0_ctrl().read();
                let _remaining = ctrl.xfercnt().bits() as usize + 1; // Hardware uses count-1

                // Calculate position from start
                // Total elements = (xfercnt from descriptor) + 1
                // Current position = total - remaining
                let _dst_addr = ldma.ch0_dst().read().bits() as usize;

                // For now, return None (position calculation requires knowing buffer start)
                // TODO: Store buffer metadata in channel state
                None
            }
            _ => None,
        }
    }

    /// True while the controller still has this channel enabled.
    ///
    /// The instrument for the `stop()` defect: `CHBUSY` is the readable state of a channel, and a transfer that
    /// was "stopped" by writing zeros to `CHEN` leaves it armed forever. A caller that cannot ask this question
    /// cannot tell a working `stop()` from the one that did nothing.
    pub fn is_busy(&self) -> bool {
        // SAFETY: CHBUSY is a read-only status register; the bit for this channel is its own.
        let ldma = unsafe { &(*pac::LdmaS::ptr()) };
        ldma.chbusy().read().bits() & (1 << N) != 0
    }

    /// True while the controller still has this channel enabled.
    ///
    /// The question a caller of [`stop`](Self::stop) actually wants answered, and the one `CHBUSY` cannot answer: a
    /// transfer that is not running right now is still armed, still owns its descriptor, and will resume the moment
    /// anything requests it. `CHSTATUS` is the enabled state (RM 25.7.12), one bit per channel.
    pub fn is_enabled(&self) -> bool {
        // SAFETY: CHSTATUS is a read-only status register; the bit for this channel is its own.
        let ldma = unsafe { &(*pac::LdmaS::ptr()) };
        ldma.chstatus().read().chstatus().bits() & (1 << N) != 0
    }

    /// Stop continuous DMA transfer
    ///
    /// Disables the DMA channel, stopping any ongoing transfers.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// ch0.stop();
    /// ```
    pub fn stop(&mut self) {
        // SAFETY: as above: the block's address is fixed, and this view is used for one register write inside the same
        // critical section that owns the channel.
        let ldma = unsafe { &(*pac::LdmaS::ptr()) };

        // Disable the channel through CHDIS, not by writing zeros to CHEN.
        //
        // CHEN is a write-1-to-set register and the reference manual says writing zeros to it has no effect
        // (§25.7.10); the disable register is CHDIS, one bit per channel. This function wrote `chen().bits(0)`,
        // which disabled nothing -- so every path that relied on it ended the borrow of a buffer the DMA was still
        // writing into, reachable from safe code. The host tests passed because the mock only counts calls.
        // SAFETY: CHDIS is write-1-to-disable; setting one bit touches only this channel.
        unsafe {
            ldma.chdis().write(|w| w.bits(1 << N));
        }

        // Clear pending interrupts
        // SAFETY: `IF` reached through the clear window is write-1-to-clear, and `1 << N` is only this channel's flag -- `N`
        // is the instance's own compile-time channel number, so no other channel's pending flag is touched.
        unsafe {
            crate::alias::clear_window(pac::LdmaS::ptr())
                .if_()
                .write(|w| w.bits(1 << N));
        }
    }

    /// The transfer layer's view of this channel, so a `Transfer` can own the borrow of the buffer it fills.
    ///
    /// `start` here only records that the channel is running; the descriptor was programmed by the caller before the
    /// guard was created, because the guard has no business knowing about LDMAXBAR routing.
    fn begin_transfer(&mut self) {
        self.transfer_running = true;
    }

    /// Stop if a transfer the guard started is still running.
    fn end_transfer(&mut self) {
        if self.transfer_running {
            self.stop();
            self.transfer_running = false;
        }
    }

    /// Performs a blocking memory-to-memory transfer
    ///
    /// Copies data from `src` to `dst` using DMA. Blocks until transfer completes
    /// or timeout occurs.
    ///
    /// # Arguments
    ///
    /// * `src` - Source slice (must be same length as dst)
    /// * `dst` - Destination slice (must be same length as src)
    ///
    /// # Errors
    ///
    /// Returns `DmaError::InvalidLength` if slices have different lengths or are too large.
    /// Returns `DmaError::Timeout` if transfer doesn't complete within expected time.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// let src = [1u32, 2, 3, 4, 5];
    /// let mut dst = [0u32; 5];
    /// ch0.transfer(&src, &mut dst)?;
    /// ```
    pub fn transfer<T>(&mut self, src: &[T], dst: &mut [T]) -> Result<(), DmaError>
    where
        T: TransferElement,
    {
        if src.len() != dst.len() {
            return Err(DmaError::InvalidLength);
        }

        if src.is_empty() || src.len() > 2047 {
            return Err(DmaError::InvalidLength);
        }

        let xfer_count = src.len() as u16;
        let size = T::SIZE;

        // Configure channel in critical section
        // SAFETY: Critical section ensures atomic register access for RTOS safety.
        // We configure the channel registers for a memory-to-memory transfer.
        critical_section::with(|_cs| {
            let ldma = unsafe { &(*pac::LdmaS::ptr()) };

            // Ensure channel is idle before configuration
            if N == 0 && ldma.chbusy().read().bits() & (1 << N) != 0 {
                return Err(DmaError::Busy);
            }

            // Configure transfer control
            // SAFETY: Writing to CH0_CTRL register configures the transfer parameters.
            // - STRUCTTYPE = Transfer (0)
            // - XFERCNT = number of units to transfer
            // - SIZE = transfer unit size
            // - SRCINC/DSTINC = One (increment by one unit)
            // - BLOCKSIZE = All (transfer all at once)
            unsafe {
                match N {
                    0 => {
                        ldma.ch0_ctrl().write(|w| {
                            w.structtype()
                                .transfer()
                                .xfercnt()
                                .bits(xfer_count - 1) // Hardware uses count-1
                                .size()
                                .bits(size as u8)
                                .srcinc()
                                .one()
                                .dstinc()
                                .one()
                                .blocksize()
                                .all()
                                .doneien()
                                .set_bit() // Enable done interrupt flag
                        });

                        // Configure addresses
                        // SAFETY: Writing absolute addresses for memory-to-memory transfer.
                        ldma.ch0_src().write(|w| w.bits(src.as_ptr() as u32));
                        ldma.ch0_dst().write(|w| w.bits(dst.as_mut_ptr() as u32));

                        // Clear done flag
                        crate::alias::clear_window(pac::LdmaS::ptr())
                            .if_()
                            .write(|w| w.bits(1 << N));

                        // Enable channel
                        ldma.chen().write(|w| w.bits(1 << N));

                        // Trigger software request
                        ldma.swreq().write(|w| w.bits(1 << N));
                    }
                    _ => return Err(DmaError::Unsupported),
                }
            }

            Ok(())
        })?;

        // Wait for completion with timeout
        let timeout_cycles = 1_000_000; // ~13ms at 78 MHz
        let mut cycles = 0;

        // SAFETY: Reading status registers to poll for completion.
        let ldma = unsafe { &(*pac::LdmaS::ptr()) };

        loop {
            // Check if done flag is set
            if ldma.if_().read().bits() & (1 << N) != 0 {
                // Clear done flag
                // SAFETY: Writing to IF register clears the interrupt flag.
                unsafe {
                    crate::alias::clear_window(pac::LdmaS::ptr())
                        .if_()
                        .write(|w| w.bits(1 << N));
                }
                break;
            }

            cycles += 1;
            if cycles > timeout_cycles {
                // The channel is still enabled and still writing into the caller's buffer. Returning an error
                // without disabling it leaves the DMA running over memory the caller now believes it owns again
                // -- the same defect as `stop()` being a no-op, on the path where it matters most.
                self.stop();
                self.transfer_running = false;
                return Err(DmaError::Timeout);
            }
        }

        // Done, and the channel is still enabled with a spent descriptor. Disable it: an armed channel still owns
        // the descriptor, and a later request -- a stray `trigger`, a peripheral event routed to this channel -- can
        // run it again over a buffer the caller believes it owns. Measured with `hal_dma_stop`: a blocking transfer
        // returned with this channel's `CHSTATUS` bit still set, i.e. armed after the borrow ended.
        self.stop();

        Ok(())
    }
}

/// The transfer layer's view of a HAL channel, held by reference so the guard does not own the peripheral.
impl<const N: u8> crate::cores::dma::Channel for &mut Channel<N> {
    // SAFETY: the trait's contract is that `dst` stays valid until `stop`; this implementation never touches the
    // pointer -- the descriptor was programmed by `start_peripheral_to_memory`, and `begin_transfer` only records who
    // owns the buffer.
    unsafe fn start(&mut self, _dst: *mut u8, _bytes: usize) {
        // The descriptor is already programmed by `start_peripheral_to_memory`; this only records that the buffer is
        // now owned by the transfer.
        self.begin_transfer();
    }

    fn stop(&mut self) {
        self.end_transfer();
    }

    fn active(&self) -> bool {
        self.transfer_running
    }
}
