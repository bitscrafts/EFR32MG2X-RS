#!/bin/bash
# Does the board reset? Sample the record five times and check whether `seconds` grows or starts over.
#
# The symptom this investigates: the operator saw "the LED stays on for a while and then goes off", and the
# phone cannot find the device. A board that resets explains both: it stops advertising during boot and
# starts counting seconds from zero again.
set -uo pipefail
ADDR=0x2003F000

read_record() {
  sudo -n openocd -f interface/cmsis-dap.cfg -f /tmp/openocd-mg24-mini.cfg \
    -c 'init; halt' -c "mdw $ADDR 72" -c 'resume; shutdown' 2>/dev/null \
    | sed -n 's/^0x2003f[0-9a-f]*: \(.*\)/\1/p' | tr '\n' ' '
}

previous=""
for i in 1 2 3 4 5; do
  RAW=$(read_record)
  SEQ=$(printf '%s' "$RAW" | awk '{print strtonum("0x"$2)}')
  MSG=$(printf '%s' "$RAW" | tr -d '\0' | grep -o "seconds=[0-9]*" | head -1)
  SECS=$(printf '%s' "$MSG" | cut -d= -f2)
  echo "sample $i: seq=$SEQ ${MSG:-<record with no seconds>}"
  if [ -n "$SECS" ] && [ -n "$previous" ] && [ "$SECS" -lt "$previous" ]; then
    echo "  *** seconds DECREASED ($previous -> $SECS): the board RESET ***"
  fi
  [ -n "$SECS" ] && previous="$SECS"
  sleep 25
done
