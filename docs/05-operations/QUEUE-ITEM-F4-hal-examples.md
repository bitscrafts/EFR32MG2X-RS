# Queue item F4 -- 44 of the 52 HAL examples are board programs, so the HAL keeps the ones that need no board

**Objective.** 44 of the 52 HAL examples are board programs, so the HAL keeps the ones that need no board.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

An example that names a board pin teaches the board, not the crate. 44 of the 52 examples in the HAL are board programs:
a product without that board cannot run them, and a reviewer reading them learns a pin map that is not the crate's.

## Requirements

R1 -- every example is classified.
Worked example: `scripts/hal-examples-allowlist.txt` lists the examples that still need a board; every other example
compiles for the HAL alone.

R2 -- the ones that need a board move to the BSP.
Worked example: `xiao_mg24_i2c_read.rs` lives under the BSP crate's `examples/` and builds with it.

R3 -- every HAL module still has an example.
Worked example: a module in `src/` with no example in `examples/` is reported by `scripts/check-hal-examples.py`.

## Files

`crates/efr32mg2x-hal/examples/`, `crates/efr32mg2x-bsp-xiao-mg24/examples/`, `scripts/check-hal-examples.py` (to be created),
`scripts/hal-examples-allowlist.txt` (to be created).

## TDD contract

| test | input | expected output |
|---|---|---|
| a module with no example | `spi` | reported |
| a board example in the HAL | one that names a pin | reported |
| after the move | the same example under the BSP | builds |

## Exit criteria

- [ ] `python3 scripts/check-hal-examples.py --self-test`
- [ ] `python3 scripts/check-hal-examples.py`
- [ ] `cargo build -p efr32mg2x-hal --examples --target thumbv8m.main-none-eabihf`

## Guardrails

- Do NOT delete an example that needs a board: it moves.
- Do NOT move an example that already builds without a board.
- Do NOT change example behaviour beyond the move.
