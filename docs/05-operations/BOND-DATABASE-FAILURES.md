# The bond database — the state that locks the device

Two incidents, two lost sessions. It is the only state of the device that survives a
reset and that leaves it somewhere it does not get out of on its own.

## The symptom, the same both times

```
    the board is powered, the LED says it is advertising
    the app finds nothing
    a BLE scanner finds nothing either
    there is no error anywhere -- not on the phone, not on the LED, not in the firmware
```

It is the worst kind of failure: **the device looks healthy.** The red LED on the XIAO means
"ready to pair", so the indication we have says the opposite of what is going on.

## What was measured, and what was not

**2026-11-17** — the board stopped booting after a sequence of pairing attempts.
`RAILCb_AssertFailed`. The `module_nvm3_wipe` was born from this incident.

**2026-11-21, at the presentation** — the board was advertising (LED on), the app would not
connect, the Mac did not see it either. Recovered on lnx with `scripts/recover-bonds.sh`: NVM3
wipe and reflash. It connected first time.

**What was NOT isolated:** the cause. The wipe, the reflash and the reset were done
**together** — three variables at once. Any one of them may have been the one that fixed it:

| hypothesis | how it would have been told apart |
|---|---|
| inconsistent bond database | erase only the NVM3 and restart, without reflashing |
| firmware different from the one running | reflash without erasing the NVM3 |
| stack stuck in RAM | a plain reset, touching nothing |
| orphan bond on the phone side | forget the device on the phone only |

**None of these was done.** The record keeps the main hypothesis identified and the
admission that it was not proven. Do not repeat the sentence "it was the bond database" as
if it were a measurement.

## What changed because of this (2026-11-21)

The firmware erases the bonds **on every boot**, before advertising. With
`SECURITY_REQUIRED = false` the connection is not encrypted, so the bonds bought nothing in
exchange — they were state burning with no counterpart, and the only place where the device
could lock itself up.

The effect is what matters to the product: **replacing or reinstalling the app can no longer
break the connection**, and no boot inherits state from a previous session. Confirmed by the
operator: the app connects after being reinstalled, and from another computer.

What this does **not** guarantee: a stack that fails at boot for another reason (the case of
2026-11-17) still needs the wipe. That is why the recovery stayed in a versioned script, and
not in anybody's head.

## How it is recovered

```bash
bash scripts/recover-bonds.sh              # wipes bonds + restores the firmware
bash scripts/recover-bonds.sh --firmware   # firmware only, bonds untouched
```

The `--firmware` exists so that what was not done on 21/11 can be done: change **one**
variable and try again.

## What is left to do

- **The app does not say why it found nothing.** It does not distinguish "I saw zero
  devices" from "I saw three and none had the service". That is what left us without a
  diagnosis today.
- **There is no path on the board to forget bonds without a laptop.** A GATT characteristic,
  or a long press, would turn a half-hour recovery into a five-second gesture.
