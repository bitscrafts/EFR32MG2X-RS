# The `*-core` crates are the bench

Stated by the operator on 2026-11-28, verbatim: *«os *core e a maneira de testar o maximo possivel sem o modulo
conectado!»* -- the core crates are the way to test as much as possible **without the module connected**.

## What that means in practice

The files in `crates/efr32mg2x-hal/src/cores/` are shared with the `libraries/*-core` crates through `#[path]`. The
HAL compiles them for the chip; the core crates compile the same text for the **host**, which is how the divider
encodings, the claim tables, the planner and the protocol state machines get tested in a second without a board on the
desk. That is the whole point of them, and it is worth more than any convenience.

Three consequences, each paid for on 2026-11-28:

1. **A core crate may not depend on anything that only exists on the target.** `defmt` is a target-side logging
   framework. A feature was added to eleven core crates to satisfy a `cfg_attr` inside a shared file; the operator
   rejected it -- correctly -- because it buys printing at the cost of the bench. The attribute was removed from the
   shared files and the printing moved to `crates/efr32mg2x-hal/src/defmt_impls.rs`, which only the HAL compiles.
2. **A feature-gated attribute in a shared file is a feature every including crate must declare.** That is how the
   mistake surfaced: `unexpected cfg condition value: defmt` in five crates that had never asked for it.
3. **Tests live with the logic, not with the crate that happens to compile it.** A core test that needs a peripheral is
   not a core test; it belongs in the HAL's example instruments instead.

## The rule, in one line

Shared logic stays free of the target; the target gets its own file for what the target alone understands.
