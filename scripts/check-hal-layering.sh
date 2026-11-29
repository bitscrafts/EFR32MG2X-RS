#!/usr/bin/env bash
# The HAL crate carries HAL examples, and a BSP's programs live in the BSP.
#
# An example in `crates/efr32mg2x-hal/examples/` shows one peripheral: it takes the peripheral from `pac::Peripherals`,
# names the pin it drives (or takes it as an argument), and never mentions a board. A program that says `board::led`,
# `board::i2c0` or `Board::new` is showing how *this board* is wired -- that is the BSP's job, and it belongs in
# `crates/xiao-mg24-bsp/examples/`.
#
# Nothing is discarded. The examples that still call `Board` move to the BSP, each module keeps a HAL-shaped example in
# their place, and `scripts/hal-layering-allowlist.txt` holds the debt, one line per example. That file may only shrink:
#
#   * an allowlist entry whose example no longer calls `Board` is refused -- rewrite the example and remove the line
#   * an example that calls `Board` and is not listed is refused -- new board code does not enter the HAL at all
#
#   bash scripts/check-hal-layering.sh            # report
#   bash scripts/check-hal-layering.sh --self-test # prove both refusals work
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

HAL=crates/efr32mg2x-hal
ALLOW=scripts/hal-layering-allowlist.txt
examples=$(find "$HAL/examples" -name '*.rs' | sort)

calls_board() { grep -qE 'board::|use efr32mg2x_hal::Board|Board::' "$1"; }

if [ "${1:-}" = "--self-test" ]; then
  tmp=$(mktemp -d) || exit 1
  trap 'rm -rf "$tmp"' EXIT
  printf 'fn main() { let b = board::led(); }\n' > "$tmp/board_example.rs"
  printf 'fn main() { let p = pac::Peripherals::take(); }\n' > "$tmp/hal_example.rs"
  calls_board "$tmp/board_example.rs" || { echo "FAIL  self-test: an example that calls board:: is not seen"; exit 1; }
  calls_board "$tmp/hal_example.rs" && { echo "FAIL  self-test: an example that never calls board:: is seen"; exit 1; }
  echo "PASS  self-test: a board example and a HAL example are told apart"
  exit 0
fi

faults=0
# 1. an example that calls Board must be on the allowlist
for f in $examples; do
  n=$(basename "$f")
  if calls_board "$f"; then
    grep -qxF "$n" "$ALLOW" || { echo "  FAIL  $n calls Board and is not on the allowlist -- board code does not enter the HAL"; faults=$((faults+1)); }
  fi
done
# 2. an allowlist entry whose example no longer calls Board must go (the list only shrinks)
while IFS= read -r n; do
  case "$n" in ''|'#'*) continue ;; esac
  f="$HAL/examples/$n"
  if [ ! -f "$f" ]; then
    echo "  FAIL  $n is on the allowlist and no longer exists -- remove the line"; faults=$((faults+1))
  elif ! calls_board "$f"; then
    echo "  FAIL  $n no longer calls Board -- remove the line from $ALLOW in the same commit"; faults=$((faults+1))
  fi
done < "$ALLOW"

total=$(echo "$examples" | grep -c .)
debt=$(grep -vcE '^#|^$' "$ALLOW")
if [ "$faults" -gt 0 ]; then
  echo "FAIL  hal layering: $faults problem(s); $debt of $total example(s) still call Board"
  exit 1
fi
echo "PASS  hal layering: no board code outside the allowlist; $debt of $total example(s) still to move to the BSP"
