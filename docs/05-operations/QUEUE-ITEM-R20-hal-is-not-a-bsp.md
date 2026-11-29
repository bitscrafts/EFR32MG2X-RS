# Queue item R20 -- no board name inside the HAL, and the no-board example still builds

**Objective.** no board name inside the HAL, and the no-board example still builds.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The HAL is published; a BSP is not. `efr32mg2x-hal` nonetheless named board pins -- `PC03`, `PC01`, `PC04`, `PD5`, `PA7`,
`XIAO`, `D10`, `PA8`, `PA9`, `PC9` -- which makes every one of those a promise to a board the crate does not own.

## Requirements

R1 -- the names are gone from the HAL.
Worked example: `grep -rn 'XIAO\|D10\|PA8\|PA9\|PC9\|PC03\|PC01\|PC04\|PD5\|PA7' crates/efr32mg2x-hal/src/` returns
nothing. Where a name was load-bearing it becomes a parameter or moves to the BSP.

R2 -- what replaces them is generic.
Worked example: a function that took `PC03` takes a `Pin` the caller hands in, and the BSP example passes its own pin.

R3 -- the no-board example still compiles and runs its check.
Worked example: `hal_no_board` builds for `thumbv8m.main-none-eabihf` and its record appears.

## Files

`crates/efr32mg2x-hal/src/`, `examples/`, `crates/efr32mg2x-bsp-xiao-mg24/`.

## TDD contract

| test | input | expected output |
|---|---|---|
| the grep | the HAL's `src/` | no match, rc 1 from grep |
| no-board build | `cargo build -p efr32mg2x-hal --target thumbv8m.main-none-eabihf` | exit 0 |
| the BSP still compiles | `cargo build -p efr32mg2x-bsp-xiao-mg24 --target thumbv8m.main-none-eabihf` | exit 0 |

## Exit criteria

- [ ] `! grep -rn 'XIAO\|D10\|PA8\|PA9\|PC9' crates/efr32mg2x-hal/src/`
- [ ] `cargo build -p efr32mg2x-hal --target thumbv8m.main-none-eabihf`
- [ ] `cargo build -p efr32mg2x-bsp-xiao-mg24 --target thumbv8m.main-none-eabihf`

## Guardrails

- Do NOT delete a function to remove a name: it moves to the BSP or takes the pin as an argument.
- Do NOT change the published API of the HAL beyond removing a board-specific constant.
- Do NOT touch the radio crates.
