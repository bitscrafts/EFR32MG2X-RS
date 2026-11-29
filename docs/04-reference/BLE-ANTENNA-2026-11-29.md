# The antenna path is never selected: what is measured, and why it belongs to the BLE phase

Recorded 2026-11-29, at the operator's word: **«o hardware esta conectado, estamos com problema com a antena (que nao é
chamada no HAL)»**, and in the same breath the order for the work ahead: **«apos a publicação do HAL o proximo sera o
ble»**. So this file exists to keep the finding alive without letting it block a HAL publication that cannot fix it.

## What is measured today

A search of every `.rs` in the repository, excluding the vendor headers and the generated bindings:

    RAIL_SetAntennaPath     0 occurrences
    RAIL_ConfigAntenna      0 occurrences   (the only hit is a comment in bluetooth-sys/build.rs about link ordering)
    RAIL_ANTENNA_AUTO       0 occurrences
    RAIL_ANTENNA_0          0 occurrences
    RAIL_SetTxPower*        0 occurrences in crates/efr32mg24-bluetooth-sys/src/
    RAIL_GetRfPath          1 occurrence, in examples/rail_ble_tx.rs

That single occurrence **reads** the path and stores three words, and it is the right instrument already:

    path_st  = RAIL_GetRfPath(handle, &mut path)        -> 0x2003_F104
    path     = the selector itself                      -> 0x2003_F108
    read_dbm = RAIL_GetTxPowerDbm(handle)               -> 0x2003_F100
    raw_level= RAIL_GetTxPower(handle)                   -> 0x2003_F10C

Nothing in the tree ever **writes** either. The radio therefore runs on whatever the library's own default is, and the
project has never asked what that default is.

## Why it is the BLE phase's row and not the HAL's

The antenna is the radio's, not the chip's. The HAL drives the MCU peripherals; `RAIL` is the radio layer and lives in
`efr32mg24-rail-sys` and the safe stack above it. Putting an antenna call in the HAL would be the same category error
as the board knowledge in `board.rs` (row R20) -- a layer owning something it does not own.

What the BLE phase has to do, in this order:

1. **Read before writing.** `rail_ble_tx` already reports `path`, `path_st`, `dbm` and the raw level. One boot gives the
   library's default path and the transmit level the project has been living with. The mailbox dump has to print those
   four words; today `scripts/read-mailbox.sh` prints only the message line.
2. **Decide which path the board wants.** `RAIL_ANTENNA_0`, `RAIL_ANTENNA_1` and `RAIL_ANTENNA_AUTO` are documented in
   `vendor/rail/rail_types.h:4355`. Which one is right is a property of the PCB, not of the part: read it off the XIAO
   schematic rather than guessing.
3. **Select it explicitly.** `RAIL_ConfigAntenna` describes an external switch and its pin locations;
   `RAIL_SetAntennaPath` tells RAIL when. Both are documented in `vendor/rail/rail.h:472`. A board with no switch wants
   neither, and saying so in the code -- with the reason -- is worth more than an absent call nobody can interpret.
4. **Set the transmit power explicitly.** 0 dBm by default is a range decision nobody made. The PA curves are already
   linked (`sl_rail_util_pa_get_tx_power_config_2p4ghz`), so the ceiling is the part's, not the build's.
5. **Measure the effect, not the call.** Two boots at the far end of the bench, same board, one with the path set and one
   without: the record is what changes. A call that returns `RAIL_STATUS_NO_ERROR` proves the register write, not the
   antenna.

## The incident worth remembering

While gathering the above, an example binary was flashed and run without first confirming it had just been built: the
`cargo build` failed on a package name (`efr32mg24-rail-sys`; the crate is `efr32mg2x-rail-sys`, the MG24/MG2x mismatch
that keeps recurring) and a stale ELF at the expected path was flashed by the `[ -n "$ELF" ]` guard that only checked
existence. It verified and ran, and the mailbox line it produced (`seq=202 status=PASS len=37 tx: rounds=143 sent=429
fail=0 hw=142`) is from that binary, of unknown vintage.

The rule that follows is the one already in `AGENTS.md` about checks: a guard that tests existence is not a guard that
tests freshness. A flash step must fail when the build failed, not fall through to whatever binary is lying there.
