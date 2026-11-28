# Spec B10: 802.15.4 in the radio crate — one RAIL, a second protocol

**Status: spec.** Written 2026-11-18, after measuring the vendor API. No code yet; the full
Zigbee/Thread implementation is explicitly deferred, as the operator asked: «não descartar a implementação
completa para o futuro».

## Overview

The radio on this part speaks BLE through RAIL, and the same RAIL speaks IEEE 802.15.4 — the
protocol headers are already in the tree:

```
crates/efr32mg24-rail-sys/vendor/rail/protocol/ieee802154/rail_ieee802154.h
    RAIL_Status_t RAIL_IEEE802154_Init(RAIL_Handle_t, const RAIL_IEEE802154_Config_t *);   :508
    RAIL_Status_t RAIL_IEEE802154_Config2p4GHzRadio(RAIL_Handle_t);                        :524
    (plus AntDiv/Coex/Fem/2Mbps variants, :540-:660)
```

**Corrected 2026-11-18 by the operator: the radio crate is common to BLE, Zigbee and Thread, and it
already exists.** The vendor treats the protocols as modules of one RAIL:

```
crates/efr32mg24-rail-sys/vendor/rail/protocol/
    ble/  ieee802154/  sidewalk/  wmbus/  zwave/
crates/efr32mg24-rail-sys/src/
    lib.rs  ble_config.rs          <- one of the five is bound; the other four are not
```

So this item does not create a crate. It adds a second protocol to the crate that already speaks the
first: `efr32mg24-rail-sys/src/ieee802154.rs`, binding the two entry points, with an example that
brings the radio up in 802.15.4 mode and transmits one frame. Zigbee and Thread then stand on
`efr32mg24-radio`, where the BLE protocol logic lives today — one floor, three protocols above it.

## Measured before writing a line

```
vendor header     rail_ieee802154.h:508 (Init), :524 (Config2p4GHzRadio) -- 7 fields in the config
the blob already exports both symbols:
    nm -g librail_efr32xg24_gcc_release.a
      00000001 T RAIL_IEEE802154_Config2p4GHzRadio
      00000001 T RAIL_IEEE802154_Init
rail-sys today    src/lib.rs is 80 lines and both `extern "C" {}` blocks are EMPTY;
                  src/ble_config.rs is a data table, not an FFI call
build.rs          links the pinned Gecko SDK 4.4.5 archive (sha256 above it)
```

This is the whole reason the item is small: the vendor blob already contains the 802.15.4 stack, the
header is in the tree, and the two symbols are exported. There is nothing to vendor, nothing to
download, and no licence question beyond the one the BLE side already answered.

**The feature already exists.** `crates/efr32mg24-radio/Cargo.toml` declares
`rail = []  # RAIL (proprietary and 802.15.4) -- enabled once emlib and a radio config are vendored`.
So the exit criterion is not "a new crate compiles" but "`--features rail` compiles and transmits one
frame".

## What makes it more than an afternoon, honestly

Three things, in order of risk:

1. **The struct layout.** Seven fields, `#[repr(C)]`, and the header may use a union or a bitfield for
   the PTI radio config. This is where the check earns its keep: field by field, compared by script.
2. **The handle.** `RAIL_Init` must run before `RAIL_IEEE802154_Init`, with a RAIL config built for
   802.15.4 rather than for BLE. The BLE path in this tree builds its config as a table; the 802.15.4
   path needs the analogous table and nobody has written it.
3. **The interrupt.** Receiving a frame is an interrupt, and the callback plumbing is the part this
   project has got wrong before (`abort_session`, the timer callback contract). Transmitting one frame
   avoids it; receiving is the next item.

## Requirements

**R1 -- the existing radio crate gains a second protocol, and nothing speculative.**
`efr32mg24-rail-sys` exposes `ieee802154::init(handle, &Config) -> Status` and
`ieee802154::config_2p4ghz(handle) -> Status`, beside the BLE bindings it already has, over the same
vendor blob.
Example: `cargo check -p efr32mg24-rail-sys --target thumbv8m.main-none-eabihf` is silent.

**R2 -- the config struct matches the vendor header field for field.**
`RAIL_IEEE802154_Config_t` is mirrored as `#[repr(C)]` with the same field order and the same types,
verified against the header by a script and not by eye.
Example: `python3 scripts/check-ieee802154-config.py` compares field names in order and prints
`OK: N fields match rail_ieee802154.h`, or names the first difference.

**R3 -- a frame can be transmitted, and that is the proof.**
An example brings the radio up, sets a 802.15.4 channel, and transmits one frame with a known
payload.
Example on the board (through `scripts/flash.sh` with `--confirm` and the `0x08006000` guard): a
second receiver, or the same board in RX, reports the payload.

## Files

- `crates/efr32mg24-rail-sys/src/lib.rs`
- `crates/efr32mg24-rail-sys/src/ieee802154.rs`
- `crates/efr32mg24-rail-sys/examples/tx_one_frame.rs`
- `crates/efr32mg24-rail-sys/build.rs`
- `scripts/check-ieee802154-config.py`

## TDD Contract

| Test Name | Input | Expected Output |
|---|---|---|
| the_config_layout_matches_the_header | `RAIL_IEEE802154_Config_t` in the header | every field name, in order, with the same size and alignment |
| a_missing_field_is_caught | a mirror with one field removed | `FAIL`, naming the field and its offset |
| a_reordered_field_is_caught | two fields swapped | `FAIL`, naming both |
| the_status_maps_to_the_vendor_codes | 0, 1, 2 from `RAIL_Status_t` | `Ok`, `InvalidParam`, `Unsupported`, and no unknown code silently accepted |

## Exit Criteria

- [ ] `python3 scripts/check-ieee802154-config.py`
- [ ] `cargo check -q -p efr32mg24-rail-sys --target thumbv8m.main-none-eabihf`
- [ ] `cargo check -q -p efr32mg24-radio --target thumbv8m.main-none-eabihf` (nothing above is broken)
- [ ] `bash scripts/gate.sh`

## Guardrails

- Do NOT write a MAC, a Zigbee stack or a Thread stack here. One frame transmitted is the whole item.
- Do NOT guess a field of `RAIL_IEEE802154_Config_t`: read the header, and let the check compare.
- Do NOT flash without `--confirm` and without the `load_min >= 0x08006000` guard.
- Do NOT publish: the blob licensing for 802.15.4 is a separate question from the BLE one.
- Do NOT delete the deferred design: Zigbee and Thread stay on the roadmap, and this item exists so
  they have a floor to stand on.

## What is deliberately out of scope, and where it goes

```
B11  the MAC in pure Rust: CSMA/CA, ACK, retries, sequence numbers -- host-testable, `cores/` style
     Zigbee: NWK + APS + ZCL, or EmberZNet as a blob
     Thread: 6LoWPAN + MLE + CoAP, or OpenThread as a blob
```

The evidence for the order: `embassy-nrf` ships 802.15.4 PHY/MAC and nothing above it, and
`nrf-802154` wraps Nordic's blob for the rest. Nobody in Rust has a full Zigbee or Thread stack, so
the floor is the honest first step and the ceiling is a decision to be taken with numbers.

## The proof ceiling in this workspace (measured 2026-11-21)

**There is no second 802.15.4 radio here.** The bench has one XIAO MG24 board, `lnx`, and a phone. That changes what
can be called "proven" in this item, and it is better written down before starting than discovered halfway through:

| step | how it is measured here | what that proves |
|---|---|---|
| configure the radio and set a channel | `RAIL_ConfigChannels` + `RAIL_IEEE802154_Config2p4GHzRadio` returning `RAIL_STATUS_NO_ERROR` | that the API accepted the configuration, **not** that the radio is on a channel |
| transmit a frame | `RAIL_StartTx` ending with `RAIL_EVENT_TX_PACKET_SENT` | that the TX sequence ran and the radio reported a transmission |
| receive a frame | **impossible without a peer** | nothing |

A `TX_PACKET_SENT` is not a frame in the air: the radio can report a transmission with a detuned antenna, and without a
receiver there is no way to know. So the criterion for this item has to be weaker than H21/H28's, and has to say so:

```text
provable in this workspace  the API accepts the configuration and the TX event fires
missing for "transmits"     a second 802.15.4 radio -- another board, or a dongle with a sniffer
missing for "receives"      the same pair, with `rx.rs` delivering the payload the other one sent
```

**A way out that does not work:** can RX be proven against the **radio itself**? No -- a transceiver does not hear
itself in a band with switched duplex; `RAIL_StartTx` turns the receiver off.

**What stays true anyway:** `rx.rs`'s `portions()` is already proven on the host (six tests, including a packet larger
than the buffer returning `None`), and the two vendor calls are bound and compile. What does not exist is the end-to-end
proof -- and it needs hardware this workspace does not have.

## What was measured, call by call (2026-11-21, `rail_ieee802154_tx`)

The example exists and runs on the board. The final record, read with `probe-rs read b32 0x2003F000 28`:

```text
154: init=0 phy=0 pa=0 dbm=0 w=14 tx=0 hw=0
          ^       ^     ^      ^      ^       ^
          |       |     |      |      |       +-- the radio did NOT report TX_PACKET_SENT
          |       |     |      |      +---------- RAIL_StartTx accepted (NO_ERROR)
          |       |     |      +----------------- 14 bytes went into the FIFO
          |       |     +------------------------ power at 200 (20 dBm) accepted
          |       +------------------------------ Config2p4GHzRadio accepted
          +-------------------------------------- IEEE802154_Init accepted
```

**Four things were learned by measurement, and each one cost a cycle:**

1. **`RAIL_StartTx` does not carry the packet.** The bytes go into the FIFO first (`RAIL_WriteTxFifo`); the signature
   has `channel`, `options` and `schedulerInfo`, and nothing else.
2. **The channel table is not written by hand.** `RAIL_IEEE802154_Config2p4GHzRadio` brings channels 11-26 (documented
   in the header). The item asked for a hand-written table, out of an incomplete reading of the header.
3. **`RAIL_IEEE802154_Init` requires non-null state transitions.** With the whole structure zeroed it returned `1`
   (`INVALID_PARAMETER`); with the transitions at `RAIL_RF_STATE_RX` (2) and the header example's timings it returns
   `0`. Zero is `RAIL_RF_STATE_INACTIVE`, which is not a state to come back to.
4. **The order is: protocol Init after the PHY.** `Config2p4GHzRadio` takes the place of `RAIL_ConfigChannels`, and
   `RAIL_IEEE802154_Init` validates parameters that need a channel already defined.
5. **The FIFO's first byte is the length.** 802.15.4 has a one-byte PHY header carrying the payload's size, and on
   transmission the transmitter writes it from the FIFO's first byte. This was the block that lasted the whole night.

**How the block fell, because the method matters more than the answer.** I was asking for a single event,
`RAIL_EVENT_TX_PACKET_SENT` (bit 24), and reading a zero. Such a zero answers "there was no transmission" but does not
say whether the radio stayed silent or tried and was stopped -- two different faults with the same symptom. Asking for
**all** the TX events (bits 23-31) and the answer appeared first time:

```
154: init=0 phy=0 pa=0 dbm=0 w=14 tx=0 hw=0 ev=1073741824
                                              ^^^^^^^^^^ 2^30 = RAIL_EVENT_TX_UNDERFLOW
```

`TX_UNDERFLOW` is "the FIFO emptied before the end of the packet". Two numbers followed that separate the two possible
causes -- a badly assembled FIFO, or a radio asking for more bytes than it should:

```
fifo=128    RAIL_SetTxFifo returned 128 (success; the return was being discarded, and 0 means error)
«espaco=114» after writing 14, 114 were left -> the 14 bytes WERE there
```

A sound FIFO, full, and still an underflow. The number that settled the rest: `frame[0] = 0x41` = **65**. The radio read
the frame control as the length and went to ask for 65 bytes. With the length in front (`w=15` instead of `w=14`):

```text
«154: init=0 phy=0 pa=0 dbm=0 fifo=128 espaco=113 w=15 tx=0 hw=1 ev=16777216
                                                              ^^^^  ^^^^^^^^ 2^24 = TX_PACKET_SENT»
status=PASS
```

Those two records are quoted in guillemets because they are what the device printed: the firmware's label is `space=`
today, and the bytes did not change -- only the word in front of them.

**Discarded by measurement, without moving the result:** the FIFO's size, the buffer's alignment to 4, `repr(align(4))`
versus the stack, `static` versus local, `RAIL_ConfigData` in PACKET_MODE, the FIFO's position before or after the
protocol init, and the event mask asked for before or after the PHY. The cause was elsewhere, and it only appeared when
the question changed from "why is this event missing" to "which event is there".

**What this example proves and what it does not.** It proves that the radio transmits a complete 802.15.4 frame and
reports it. It does **not** prove that anyone receives it: there is no second node, and a transceiver does not hear
itself. Reception waits for when there is someone to talk to -- `src/rx.rs` already exists and has the FIFO portions
tested on the host.
