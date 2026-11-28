//! 802.15.4: put the radio on 2.4 GHz and transmit one frame.
//!
//! ## What this example proves, and what it does not
//!
//! It proves that the radio transmits an 802.15.4 frame and reports it: `hw=1`, with `RAIL_EVENT_TX_PACKET_SENT`
//! raised. **It does not prove that a frame went out over the air**: there is no second 802.15.4 radio on this bench,
//! and a transceiver does not hear itself (`RAIL_StartTx` turns the receiver off). A radio reports a transmission with
//! a detuned antenna, so the radio's own report is the strongest evidence this workspace allows -- and it is weaker
//! than the EM2 and HFXO tests, which had wall-clock time on the host side.
//!
//! ## The two numbers that cost the night
//!
//! The first byte in the FIFO is not the frame control: it is the **length**. 802.15.4 has a one-byte PHY header
//! carrying the size, and on transmission it is the transmitter that writes it, from the first byte it finds. Without
//! it, the radio read `0x41` (the frame control) as 65 and raised `RAIL_EVENT_TX_UNDERFLOW` -- it asked for bytes the
//! FIFO did not have. That is why this example writes `n + 1` bytes and not `n`.
//!
//! And the event asked for is the **whole** TX mask, not just `TX_PACKET_SENT`: with a single bit set, an abort and a
//! silence give the same zero. The final record carries the `ev=` it received precisely so that the next reader does
//! not have to guess which of the two it was.
//!
//! ## After transmitting, the radio listens
//!
//! The second half of the example puts the radio in RX and spends 200 ms listening to channel 15. What is proven is
//! that the RX configuration is accepted (`rxfifo=0`, `rx=0`); what is **not** proven is reception, because there is no
//! second node on this bench and a transceiver does not hear itself. `heard=0` is measured anyway: it distinguishes
//! "nobody spoke" from "I did not ask to listen", and only the second would be a defect. Copying the packet into a
//! buffer waits for when there is someone to talk to -- code that never ran is not proven code.
//!
//! ## The channel table is not written here
//!
//! `RAIL_IEEE802154_Config2p4GHzRadio` replaces `RAIL_ConfigChannels` and, in the header's own words, "after this call,
//! channels 11-26 will be available, giving the frequencies of those channels on channel page 0, as defined by IEEE
//! 802.15.4-2011 section 8.1.2.2". Writing a table by hand would duplicate the vendor -- and the queue item that asked
//! for that table was born from an incomplete reading of this header.
//!
//! ## The frame
//!
//! A data frame with a compressed PAN ID and short addresses, addressed to the PAN broadcast:
//!
//! ```text
//! 41 88  seq  FF FF  FF FF  34 12   "dosim"
//! ^^^^^  ^^^  ^^^^^  ^^^^^  ^^^^^  ^^^^^^^
//!  FCF   seq  dstPAN dstA   srcA   payload
//! ```
//!
//! FCF `0x8841`: type 1 (data), no security, no ACK request, compressed PAN ID (bit 6), destination and source as short
//! addresses (modes 2 and 2). The FCS is not here: the radio appends it.

#![no_std]
#![no_main]

use core::ptr;

#[path = "../../xiao-mg24-bsp/examples/common/mailbox.rs"]
mod mailbox;

use efr32mg24_rail_sys as rail;
use efr32mg2x_hal::prelude::*;
use efr32mg2x_ieee802154_mac_core as mac;
use mailbox::Status;
use panic_halt as _;

/// How many packets the RADIO says it sent. The loop's counter counts calls to `RAIL_StartTx`; this one counts radio
/// interrupts, and the two disagreeing is exactly the case where the API looks fine and the air stays empty.
static mut TX_PACKET_SENT: u32 = 0;

/// The mask of events the radio raised, as it came. Asking only for `TX_PACKET_SENT` hides the difference between
/// "I did not send" and "I tried and was blocked or aborted" -- both gave the same zero.
static mut LAST_EVENTS: u32 = 0;

/// How many packets the radio said it received. Without a second node this number should stay at zero -- and a measured
/// zero is worth more than a missing field, because it distinguishes "nobody spoke" from "I did not ask to listen".
static mut RX_PACKETS: u32 = 0;

/// The RX FIFO buffer. `static` for the same reason as the TX one: the radio keeps the pointer.
static mut RX_FIFO: [u8; 256] = [0u8; 256];

/// The TX FIFO buffer. `static` and aligned to 4: RAIL keeps this pointer and reads from it during transmission, so it
/// cannot be stack memory that the compiler is free to reuse.
#[repr(align(4))]
struct FifoBuf([u8; 128]);
static mut FIFO_TX: FifoBuf = FifoBuf([0u8; 128]);

/// 802.15.4 channel 15: 2425 MHz. Channels 11-26 come from the vendor's configuration call.
const CHANNEL: u16 = 15;

/// RAIL events. Runs in interrupt context.
unsafe extern "C" fn on_rail_event(_handle: rail::RAIL_Handle_t, events: rail::RAIL_Events_t) {
    LAST_EVENTS = events as u32;

    // bit 3 of RAIL_Events_t is RAIL_EVENT_RX_PACKET_RECEIVED
    if (events & (1u64 << 3)) != 0 {
        RX_PACKETS = RX_PACKETS.wrapping_add(1);
    }

    // bit 24 of RAIL_Events_t is RAIL_EVENT_TX_PACKET_SENT
    if (events & (1u64 << 24)) != 0 {
        TX_PACKET_SENT = TX_PACKET_SENT.wrapping_add(1);
    }
}

extern "C" {
    /// Loads the amplifier's power curves into RAIL. Without it the dBm converts to 255 ("invalid") and the amplifier
    /// gets no level -- while every transmission still completes in the modem.
    fn sl_rail_util_pa_init();
    /// The 2.4 GHz configuration the vendor's own plugin uses (mode, voltage, ramp).
    fn sl_rail_util_pa_get_tx_power_config_2p4ghz() -> *mut rail::RAIL_TxPowerConfig_t;
}

/// The symbol RAIL requires to exist, even when the radio is not multiprotocol.
#[no_mangle]
pub extern "C" fn RAILCb_PaAutoModeDecision(_handle: rail::RAIL_Handle_t) {}

fn push(out: &mut [u8], mut at: usize, s: &[u8]) -> usize {
    for b in s {
        if at < out.len() {
            out[at] = *b;
            at += 1;
        }
    }
    at
}

fn push_num(out: &mut [u8], mut at: usize, mut v: u32) -> usize {
    let mut d = [0u8; 10];
    let mut n = 0;
    loop {
        d[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
        if v == 0 || n == d.len() {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        if at < out.len() {
            out[at] = d[n];
            at += 1;
        }
    }
    at
}

#[no_mangle]
pub extern "C" fn main() -> ! {
    // ## Markers, one per step
    //
    // The mailbox keeps a record: the last thing written is what gets lost. If the example hangs inside a vendor call,
    // the record says where it stopped -- and "no record" starts to mean "it hung before the first one".
    mailbox::write(Status::Info, b"154: main entered");

    let board = efr32mg2x_hal::board::Board::take().unwrap();

    // The radio is clocked by the crystal. Starting it is not enough: it has to be selected, or RAIL stays on the
    // internal HFRCO and refuses the configuration (measured earlier: `radioClock=19000kHz cfg=39000kHz`).
    unsafe {
        efr32mg24_emlib_sys::emlib_hfxo_start();
        efr32mg24_emlib_sys::emlib_clock_select_hfxo();
    }
    let mut delay = board.delay();

    mailbox::write(Status::Info, b"154: hfxo selected");

    let mut cfg: rail::RAIL_Config_t = unsafe { core::mem::zeroed() };
    cfg.eventsCallback = Some(on_rail_event);
    let handle = unsafe { rail::RAIL_Init(&mut cfg, None) };
    if handle.is_null() {
        mailbox::write(Status::Fail, b"154: RAIL_Init returned null");
        loop {
            delay.delay_ms(500);
        }
    }

    mailbox::write(Status::Info, b"154: rail init ok");

    // The amplifier, in the order the vendor's plugin expects.
    unsafe { sl_rail_util_pa_init() };
    let pa_cfg = unsafe { sl_rail_util_pa_get_tx_power_config_2p4ghz() };
    let pa_st = if pa_cfg.is_null() {
        1
    } else {
        unsafe { rail::RAIL_ConfigTxPower(handle, pa_cfg) }
    };
    let dbm_st = unsafe { rail::RAIL_SetTxPowerDbm(handle, 200) };

    mailbox::write(Status::Info, b"154: pa configured");

    // 802.15.4 on 2.4 GHz: this call brings channels 11-26 and replaces `RAIL_ConfigChannels`.
    let phy_st = unsafe { rail::RAIL_IEEE802154_Config2p4GHzRadio(handle) };

    // ## The protocol state, AFTER the PHY
    //
    // It was before, and `RAIL_IEEE802154_Init` refused it with `init=1` (`RAIL_STATUS_INVALID_PARAMETER`).
    // `Config2p4GHzRadio` "takes the place of `RAIL_ConfigChannels`", and in the vendor's examples the channel is
    // configured first and the protocol after -- Init needs a channel already defined to validate its parameters.
    //
    // The structure is `zeroed()` with `framesMask` set: addresses NULL (no filtering), ACK off, timings at zero
    // (documented as "as fast as possible"), neither promiscuous nor PAN coordinator.
    let mut std_cfg: rail::RAIL_IEEE802154_Config_t = unsafe { core::mem::zeroed() };
    std_cfg.framesMask = rail::RAIL_IEEE802154_ACCEPT_STANDARD_FRAMES as u8;
    // The values the vendor's header example uses, one by one: automatic ACK with 672 us (54-12 symbols at 16 us), and
    // the four transitions back to RX. Zero in `rxTransitions` is `RAIL_RF_STATE_INACTIVE`, which is not a state to
    // come back to -- hence the `INVALID_PARAMETER` that was being measured.
    std_cfg.ackConfig.enable = true;
    std_cfg.ackConfig.ackTimeout = 672;
    std_cfg.ackConfig.rxTransitions.success = 2; // RAIL_RF_STATE_RX
    std_cfg.ackConfig.rxTransitions.error = 2;
    std_cfg.ackConfig.txTransitions.success = 2;
    std_cfg.ackConfig.txTransitions.error = 2;
    // The state transitions, as in the header's example.
    std_cfg.timings.idleToRx = 100;
    std_cfg.timings.idleToTx = 100;
    std_cfg.timings.rxToTx = 192;
    std_cfg.timings.txToRx = 192;
    let init_st = unsafe { rail::RAIL_IEEE802154_Init(handle, &std_cfg) };
    mailbox::write(Status::Info, b"154: protocol init");

    mailbox::write(Status::Info, b"154: phy configured");

    // ## The data method, before the FIFO
    //
    // One transmission per request, not a continuous stream. The neighbouring BLE example configures this, and without
    // it `RAIL_SetTxFifo` does not even return -- measured here: the last marker was "phy configured", and the next
    // one, which should have come immediately after the FIFO, never appeared.
    let dc = rail::RAIL_DataConfig_t {
        txSource: 0, // TX_PACKET_DATA
        rxSource: 0, // RX_PACKET_DATA
        txMethod: 0, // PACKET_MODE
        rxMethod: 0, // PACKET_MODE
    };
    unsafe { rail::RAIL_ConfigData(handle, &dc) };
    mailbox::write(Status::Info, b"154: data method set");

    // The TX FIFO: `RAIL_StartTx` does not carry the packet, the bytes go in here first.
    // ## The FIFO is `static`, not a stack local
    //
    // RAIL keeps the pointer and goes on reading from that place while it transmits. A local buffer on the stack
    // survives until Rust considers it dead -- and the compiler is free to reuse that memory for something else, with
    // nothing here to stop it. Measured: with the local buffer the radio raised `RAIL_EVENT_TX_UNDERFLOW` (bit 30,
    // `ev=1073741824`) and never `TX_PACKET_SENT` -- it ran out of data halfway through the frame. A `static` has an
    // address and program lifetime, which is what the vendor's signature presupposes (in C,
    // `static uint8_t txFifo[...]`).
    //
    // The alignment to 4 stays: the vendor's signature does not document it as optional.
    // The return value is the FIFO size in bytes, and ZERO means error -- discarding it is what kept this invisible all
    // night.
    let fifo_sz = unsafe {
        rail::RAIL_SetTxFifo(
            handle,
            core::ptr::addr_of_mut!(FIFO_TX.0) as *mut u8,
            0,
            128,
        )
    };

    // ## The frame comes from the crate the tests hold to the standard
    //
    // This block built the bytes by hand, and that is exactly where today's defect was born: writing the MAC frame
    // without the length byte, and the radio reading the frame control as the size. The rule lives in
    // `libraries/ieee802154-mac-core` now, where it runs on the host and where a test proves that the first byte
    // counts the ones that follow. The example calls it, because a reimplementation beside the test is a second
    // opinion and not a proof: what flies has to be what was tested.
    //
    // The builder returns the total already with the length byte in front -- 15 bytes for this frame.
    let mut frame = [0u8; 64];
    let n = match mac::build_data_frame(
        0x07,
        mac::Address::Short {
            pan: 0x1234,
            address: 0x1234,
        },
        mac::Address::Broadcast,
        b"dosim",
        &mut frame,
    ) {
        Ok(n) => n,
        Err(_) => {
            mailbox::write(Status::Fail, b"154: frame builder refused");
            loop {
                delay.delay_ms(500);
            }
        }
    };

    mailbox::write(Status::Info, b"154: frame built");

    let written = unsafe { rail::RAIL_WriteTxFifo(handle, frame.as_ptr(), n as u16, true) };

    // And the space RAIL says is free AFTER the write: if 14 bytes went into a FIFO of 128, 114 must be left. Any other
    // number says the write did not go to the FIFO the radio uses.
    let space = unsafe { rail::RAIL_GetTxFifoSpaceAvailable(handle) };

    let mut mw = [0u8; 40];
    let mut aw = push(&mut mw, 0, b"154: wrote=");
    aw = push_num(&mut mw, aw, u32::from(written));
    mailbox::write(Status::Info, &mw[..aw]);

    // ## The event, asked for BEFORE transmitting
    //
    // It was after `RAIL_StartTx`, and a 802.15.4 frame at 250 kbps is out in under half a millisecond: the mask was
    // switched on when the event had already passed. Asking for the mask after starting the transmission is asking to
    // be told about something that has already happened.
    //
    // And it asks for ALL the TX events (bits 23..=31), not just 24: `TX_ABORTED` (26) and `TX_BLOCKED` (28) tell the
    // same story from the other side, and with only 24 an abort and a silence gave the same zero.
    let tx_events: u64 = 0x0000_0000_FF80_0000;
    unsafe { rail::RAIL_ConfigEvents(handle, tx_events, tx_events) };

    let tx_st =
        unsafe { rail::RAIL_StartTx(handle, CHANNEL, rail::RAIL_TX_OPTIONS_DEFAULT, ptr::null()) };

    let mut mt = [0u8; 40];
    let mut at2 = push(&mut mt, 0, b"154: started=");
    at2 = push_num(&mut mt, at2, u32::from(tx_st));
    mailbox::write(Status::Info, &mt[..at2]);

    // A wait bounded by the radio's event. The CPU cycle is the time base because the HAL's `Delay` is calibrated by
    // the clock the Board knows, and here the crystal was selected from outside (emlib).
    // ## Starting the cycle counter, or the wait is infinite
    //
    // `dwt::cycles()` only READS the counter; starting it is `dwt::start()`. Without that call `CYCCNT` stays at zero,
    // `since(t0)` returns zero for ever, and a "bounded" loop never ends. Measured here: the last marker was
    // "started=0" and the final record never appeared.
    let _ = unsafe { efr32mg2x_hal::dwt::start() };
    let t0 = efr32mg2x_hal::dwt::cycles();
    while efr32mg2x_hal::dwt::since(t0) < 39_000 * 50 {
        core::hint::spin_loop();
    }

    let hw = unsafe { TX_PACKET_SENT };

    // ## Putting the radio to listen, and saying what was heard
    //
    // What can be proven on this bench is that the RX configuration is accepted and that the radio goes into listen
    // mode. What CANNOT be proven is reception: there is no second node, and a transceiver does not hear itself.
    // Copying the packet into a buffer waits for when there is someone to talk to -- code that never ran is not proven
    // code, and writing it now would only add to what this example claims without being able to show.
    //
    // `heard` is measured anyway: a zero here distinguishes "nobody spoke on channel 15" from "I did not ask to
    // listen", and only the second would be a defect.
    let mut rx_len: u16 = 256;
    let rxfifo_st = unsafe {
        rail::RAIL_SetRxFifo(
            handle,
            core::ptr::addr_of_mut!(RX_FIFO) as *mut u8,
            &mut rx_len,
        )
    };
    let rx_events: u64 = tx_events | (1u64 << 3);
    unsafe { rail::RAIL_ConfigEvents(handle, rx_events, rx_events) };
    let rx_st = unsafe { rail::RAIL_StartRx(handle, CHANNEL, ptr::null()) };

    // Two hundred milliseconds listening: time to spare for a 802.15.4 frame at 250 kbps to appear, if anyone were
    // speaking on this channel.
    let t_rx = efr32mg2x_hal::dwt::cycles();
    while efr32mg2x_hal::dwt::since(t_rx) < 39_000 * 200 {
        core::hint::spin_loop();
    }
    let heard = unsafe { RX_PACKETS };

    let mut m = [0u8; 120];
    let mut at = 0;
    at = push(&mut m, at, b"154: init=");
    at = push_num(&mut m, at, u32::from(init_st));
    at = push(&mut m, at, b" phy=");
    at = push_num(&mut m, at, u32::from(phy_st));
    at = push(&mut m, at, b" pa=");
    at = push_num(&mut m, at, u32::from(pa_st));
    at = push(&mut m, at, b" dbm=");
    at = push_num(&mut m, at, u32::from(dbm_st));
    at = push(&mut m, at, b" fifo=");
    at = push_num(&mut m, at, u32::from(fifo_sz));
    at = push(&mut m, at, b" space=");
    at = push_num(&mut m, at, u32::from(space));
    at = push(&mut m, at, b" w=");
    at = push_num(&mut m, at, u32::from(written));
    at = push(&mut m, at, b" tx=");
    at = push_num(&mut m, at, u32::from(tx_st));
    at = push(&mut m, at, b" hw=");
    at = push_num(&mut m, at, hw);
    at = push(&mut m, at, b" ev=");
    at = push_num(&mut m, at, unsafe { LAST_EVENTS });
    at = push(&mut m, at, b" rxfifo=");
    at = push_num(&mut m, at, u32::from(rxfifo_st));
    at = push(&mut m, at, b" rx=");
    at = push_num(&mut m, at, u32::from(rx_st));
    at = push(&mut m, at, b" heard=");
    at = push_num(&mut m, at, heard);

    // Passes only if the configuration was accepted (0 = RAIL_STATUS_NO_ERROR), the `StartTx` was accepted, the radio
    // reported at least one transmission, and listening started. What this does NOT say is that a frame went out over
    // the air or that anyone heard it -- see the top of the file.
    let ok = phy_st == 0 && tx_st == 0 && hw > 0 && rxfifo_st == 0 && rx_st == 0;
    mailbox::write(if ok { Status::Pass } else { Status::Fail }, &m[..at]);

    loop {
        delay.delay_ms(500);
    }
}
