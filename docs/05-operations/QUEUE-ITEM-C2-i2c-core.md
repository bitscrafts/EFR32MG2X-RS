# Spec: i2c moves into the HAL, one copy only (H-pub 2/6)
#: depends=C1 status=- block=-

## Overview

The same move as C1, applied to `i2c`. The source now lives in
`crates/efr32mg2x-hal/src/core/i2c.rs` and the crate in `libraries/i2c-core` stays as a test
harness, compiling that same file through `#[path]`. One copy, two compilers: the host runs
the tests, the target produces the firmware.

## Requirements

**R1 -- the check covers 2 cores and still catches one copy.**
`scripts/check-core-split.py` now reads the shims of every moved core.
Example: with `2` cores moved it prints `OK: 2 cores, one copy each`.

**R2 -- the i2c tests still run on the host, with no hardware.**
Example: `cargo test -p efr32mg2x-i2c-core --target x86_64-unknown-linux-gnu` passes.

**R3 -- the HAL still compiles on the host and on the target.**
Example: `cargo check -p efr32mg2x-hal --target x86_64-unknown-linux-gnu --no-default-features --features mg24` and
`bash scripts/gate.sh` green.

## Files

- `libraries/i2c-core/src/lib.rs`
- `crates/efr32mg2x-hal/src/core/i2c.rs`
- `crates/efr32mg2x-hal/src/core/mod.rs`
- `crates/efr32mg2x-hal/src/i2c.rs`
- `crates/efr32mg2x-hal/Cargo.toml`
- `scripts/check-core-split.py`

## TDD Contract

| Test Name | Input | Expected Output |
|---|---|---|
| the_second_core_is_covered_too | 2 shims, all pointing at existing HAL files | `OK`, count is 2 |
| a_copy_of_the_second_core_is_caught | `i2c-core/src/lib.rs` with bodies pasted back | `FAIL`, naming the file |
| no_shim_points_outside_the_tree | a `#[path]` pointing at `/projects/...` | `FAIL` |

## Exit Criteria

- [ ] `python3 scripts/check-core-split.py`
- [ ] `cargo test -q -p efr32mg2x-i2c-core --target x86_64-unknown-linux-gnu`
- [ ] `bash scripts/gate.sh`

## Guardrails

- Do not copy the file: two copies is the failed item, even with the tests green.
- Do not publish and do not flash.
- One core per item.
