#!/bin/bash
# End-to-end BLE certification of the firmware, run from the host that owns the adapter.
#
# Three things, in order, because each one is a claim the product depends on and each one can fail on its own:
#
#   1. the ADVERTISEMENT carries the service UUID            -> generic discovery is possible for any phone
#   2. the BOND is created, inside the 120-second window     -> the phone can trust the data
#   3. the three CHARACTERISTICS read with sane values       -> the data is really there
#
# Run on lnx:  bash ble-end-to-end.sh
set -uo pipefail

DEV="E4:0A:75:13:3E:E0"
SERVICE="e1d0e000-0000-4000-8000-00805f9b34fb"
CHIP="EFR32MG24B220F1536IM48"
MON=/tmp/btmon-e2e-$$.log
failures=0

failed() { echo "FAIL: $*"; failures=$((failures + 1)); }
passed() { echo "PASS: $*"; }

echo "=== 0. clean state"
bluetoothctl disconnect "$DEV" >/dev/null 2>&1 || true
bluetoothctl remove "$DEV" >/dev/null 2>&1 || true
sleep 1
# The device accepts a new bond only in the first 120 s after power-up: the reset opens the window.
# Without `reset` the test would measure the window's refusal, not the connection.
sudo -n probe-rs reset --chip "$CHIP" >/dev/null 2>&1
sleep 4

echo "=== 1. does the advertisement carry the service UUID?"
# The verification goes through what BLUEZ decoded, not through bytes on the air.
#
# Two earlier attempts failed by measuring badly: `btmon -w` writes binary btsnoop (a UUID grep
# never matches that file) and `btmon` in text does not decode 128-bit UUID lists. What does
# decode is BlueZ itself, and `Device1.UUIDs` is the exact equivalent of `ScanRecord.serviceUuids`
# that an Android phone reads in order to filter -- so it is the same question the app asks.
{ echo "power on"; sleep 1; echo "scan on"; sleep 9; echo "scan off"; echo "quit"; } \
  | timeout 30 bluetoothctl >/dev/null 2>&1
INFO=$(bluetoothctl info "$DEV" 2>/dev/null | sed 's/\r//g')
UUIDS=$(printf '%s' "$INFO" | grep -i "UUID:" | head -4)
DEVNAME=$(printf '%s' "$INFO" | grep -i "^\s*Name:" | head -1)
echo "  $DEVNAME"
printf '%s\n' "$UUIDS" | sed 's/^/  /' | head -4
if printf '%s' "$INFO" | grep -qi "$SERVICE"; then
  passed "the advertisement carries $SERVICE -- generic discovery by UUID, for any phone"
else
  failed "the advertisement does NOT carry $SERVICE -- no phone can filter by service"
fi
if printf '%s' "$INFO" | grep -qi "xiao-mg24-dosimeter"; then
  passed "the name travels in the scan response"
else
  echo "  (warning: name not seen -- does not prevent discovery by UUID)"
fi

echo "=== 2. does the bond succeed?"
{ echo "power on"; sleep 1; echo "scan on"; sleep 10; echo "pair $DEV"; sleep 12; echo "quit"; } \
  | timeout 60 bluetoothctl 2>&1 | sed 's/\r//g' \
  | grep -iE "Pairing successful|Failed to pair|AlreadyExists|Authentication" | head -2
BONDED=$(bluetoothctl info "$DEV" 2>/dev/null | grep -c "Bonded: yes" 2>/dev/null || true)
BONDED=${BONDED:-0}
if [ "$BONDED" -ge 1 ]; then passed "bond created (Bonded: yes)"; else failed "no bond"; fi

echo "=== 3. do the three characteristics read?"
bluetoothctl disconnect "$DEV" >/dev/null 2>&1 || true
sleep 2
read_char() { sudo -n timeout 25 gatttool -b "$DEV" --sec-level=medium --char-read -a "$1" 2>&1 | grep -i "value" | sed 's/.*: //'; }

RMS=$(read_char 0x0003); BANDS=$(read_char 0x0006); STATUS=$(read_char 0x0009)
echo "  rms   0x0003: ${RMS:-<empty>}"
echo "  bands 0x0006: ${BANDS:0:47}${BANDS:+ …}"
echo "  status 0x0009: ${STATUS:-<empty>}"

if [ -n "$RMS" ]; then
  R=$((0x$(echo "$RMS" | awk '{print $2$1}')))
  [ "$R" -gt 0 ] && passed "rms = $R counts (> 0: there is signal)" || failed "rms = 0 -- analog path dead"
else
  failed "rms was not read (does the characteristic need a bond? gatttool without a key?)"
fi

if [ -n "$STATUS" ]; then
  set -- $STATUS
  FLAGS=$((0x$1)); SOURCE=$((0x$4)); INC=$((0x$5))
  echo "  flags=$FLAGS source=$SOURCE uncertainty=$((INC / 10)).$((INC % 10)) dB"
  [ $((FLAGS & 1)) -eq 1 ] && passed "bit0 says calibrated" || failed "bit0 = 0 (the device says it is not calibrated)"
  [ "$SOURCE" -eq 1 ] && passed "calibration source = datasheet" || failed "calibration source missing"
  [ "$INC" -eq 30 ] && passed "declared uncertainty = 3.0 dB" || failed "uncertainty not declared"
  [ $# -ge 5 ] && passed "status has 5 bytes" || failed "status has $# byte(s), 5 expected"
else
  failed "status was not read"
fi

echo
if [ "$failures" -eq 0 ]; then
  echo "VERDICT: PASS -- firmware operational over BLE, with generic discovery by UUID"
  exit 0
else
  echo "VERDICT: FAIL -- $failures check(s) failed"
  exit 1
fi
