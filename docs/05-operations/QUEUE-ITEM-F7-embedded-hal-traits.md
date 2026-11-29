# Queue item F7 -- a trait is declared only when a second implementation exists, and the embedded-hal gap is closed where the peripheral fits

**Objective.** a trait is declared only when a second implementation exists, and the embedded-hal gap is closed where the peripheral fits.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

`traits.rs` files declare shapes with no implementation -- `spi/traits.rs` is empty, and the module headers now say why.
Meanwhile the ecosystem's traits are missing where the peripheral is a textbook fit: `pin` is not an
`embedded_hal::digital::OutputPin`, `delay` is not a `DelayNs`, `adc` is not an `adc::OneShot`.

## Requirements

R1 -- the gap is enumerated.
Worked example: `docs/04-reference/EMBEDDED-HAL-COVERAGE.md` lists, per peripheral, the ecosystem trait, and one of
`implemented`, `fits`, `does not fit` with a reason.

R2 -- the ones that fit are implemented.
Worked example: `Pin` implements `OutputPin` and `InputPin`; `Delay` implements `DelayNs`; the crate builds with
`--features embedded-hal` and without it.

R3 -- a `traits.rs` with no implementation says so.
Worked example: `spi/traits.rs` carries a line naming what would have to exist for it to have an implementation.

## Files

`crates/efr32mg2x-hal/src/pin/`, `crates/efr32mg2x-hal/src/delay/`, `crates/efr32mg2x-hal/src/adc/`,
`crates/efr32mg2x-hal/Cargo.toml`, `docs/04-reference/EMBEDDED-HAL-COVERAGE.md` (to be created).

## TDD contract

| test | input | expected output |
|---|---|---|
| the coverage table | the doc | every peripheral has a verdict and a reason |
| the impls | `cargo build --features embedded-hal` | exit 0 |
| without the feature | `cargo build` | exit 0 |
| a call through the trait | a host test using `OutputPin::set_high` | compiles and passes |

## Exit criteria

- [ ] `cargo build -p efr32mg2x-hal --features embedded-hal --target thumbv8m.main-none-eabihf`
- [ ] `cargo build -p efr32mg2x-hal --target thumbv8m.main-none-eabihf`
- [ ] `test -f docs/04-reference/EMBEDDED-HAL-COVERAGE.md`

## Guardrails

- Do NOT implement a trait by changing what the driver does: the trait is a view of the existing behaviour.
- Do NOT add a second write path: `OutputPin::set_high` calls what `Pin::set` calls.
- Do NOT make `embedded-hal` a hard dependency: it is a feature, optional.
