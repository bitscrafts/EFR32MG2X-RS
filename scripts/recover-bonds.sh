#!/bin/bash
# Recover the board when it advertises but nothing connects to it.
#
# Symptom: the LED says it is advertising, the app finds nothing, a scanner finds nothing either,
# and there is no error anywhere. Two measured occurrences (2026-11-17 and 2026-11-21).
#
# What it does, in the right order: erases ONLY the bond database (NVM3, 5 pages, with the module's
# guard above the application floor) and restores the firmware. It is two variables at once -- this is
# recovery, not diagnosis, and the record in docs/05-operations/BOND-DATABASE-FAILURES.md says so with
# the same clarity.
#
# Usage:
#   bash scripts/recover-bonds.sh              # erase bonds + restore the firmware
#   bash scripts/recover-bonds.sh --firmware   # only restore the firmware (do not erase bonds)
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export PATH=/usr/local/cargo/bin:$PATH

FLASH_HOST=${FLASH_HOST:-10.10.10.217}
FLASH_USER=${FLASH_USER:-mvcorrea}
TARGET=thumbv8m.main-none-eabihf
FIRMWARE_ONLY=0
[ "${1:-}" = "--firmware" ] && FIRMWARE_ONLY=1

flash_one() { # <example> <features>
    local ex=$1 feats=$2 elf=target/$TARGET/release/examples/$1
    echo "== build $ex"
    cargo build --release -p efr32mg2x-xiao-bsp --example "$ex" --features "$feats" \
        --target "$TARGET" 2>&1 | grep -E "^error" -A3 | head -6
    [ -f "$elf" ] || { echo "REFUSE: no ELF for $ex"; return 1; }
    echo "== flash $ex"
    FLASH_HOST=$FLASH_HOST FLASH_USER=$FLASH_USER bash scripts/flash.sh "$elf" --confirm --run \
        > "/tmp/recover-$ex.log" 2>&1
    local rc=$?
    grep -E "load_min=|Verification" "/tmp/recover-$ex.log" | head -2
    echo "rc=$rc"
    return $rc
}

if [ "$FIRMWARE_ONLY" -eq 0 ]; then
    echo "### 1/2 erase the bond database (NVM3 only, guard active)"
    flash_one module_nvm3_wipe "sense stack" || { echo "FAILED the wipe"; exit 1; }
    sleep 2
else
    echo "### 1/2 skipped (--firmware: the bond database stays as it is)"
fi

echo "### 2/2 restore the dosimeter firmware"
flash_one module_ble_dosimeter "stack sense external-bonding" || { echo "FAILED the firmware"; exit 1; }

echo
echo "### probe"
ssh -o BatchMode=yes "$FLASH_USER@$FLASH_HOST" \
    "sudo -n probe-rs list 2>/dev/null | grep -c CMSIS-DAP" | sed 's/^/probes: /'
echo "done -- open the app and connect. If it does not connect, the next step is to record why it failed."
