#!/bin/bash
# Wait for the board to write a valid record again, and say what it found.
#
# Usage: bash wait-for-record.sh [seconds]
# It exists so the operator can power-cycle the board and the agent can confirm, without guessing.
set -uo pipefail
TIMEOUT="${1:-180}"
ADDR=0x2003F000
START=$(date +%s)

while [ $(( $(date +%s) - START )) -lt "$TIMEOUT" ]; do
  TEXT=$(sudo -n openocd -f interface/cmsis-dap.cfg -f /tmp/openocd-mg24-mini.cfg \
    -c 'init; halt' -c "mdw $ADDR 72" -c 'resume; shutdown' 2>/dev/null \
    | sed -n 's/^0x2003f[0-9a-f]*: \(.*\)/\1/p' | tr '\n' ' ')
  if printf '%s' "$TEXT" | grep -q "seconds="; then
    echo "VALID RECORD:"
    printf '%s\n' "$TEXT" | tr -s ' ' | cut -c1-400
    exit 0
  fi
  echo "  no record yet ($(( $(date +%s) - START ))s) -- core says $(printf '%s' "$TEXT" | cut -c1-40)"
  sleep 12
done
echo "NO RECORD in ${TIMEOUT}s -- the board is still not writing"
exit 1
