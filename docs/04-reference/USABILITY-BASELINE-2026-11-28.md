# Usability baseline: what a stranger meets, measured 2026-11-28

"Production ready" needs a floor of **usability**, not only of correctness: a person with a product to ship has to
be able to use this crate without doubting it. That is a measurable property, and this file is the measurement --
not a verdict. Every number here was produced by a command in this file, so it can be re-run and disagreed with.

## The numbers

| What a reader needs | Measured | Command that produces it |
|---|---|---|
| A first example that compiles | **1 of 1, after two fixes** (see below) | `bash scripts/check-readme-snippet.sh` |
| Runnable examples in the API docs (doctests) | **0** | `cargo test -p efr32mg2x-hal --doc` cannot build it: `no_std` + Cortex-M asm, so the crate has none by construction |
| Public functions with a documented example | **53 of 466** (11%) | `grep -rc '# Example' crates/efr32mg2x-hal/src` |
| Error types a caller can print or log | **3 of 17** (`i2c`, `spi`, `timer` implement `Display`; **14 do not**) | `for f in $(grep -rl 'pub enum Error' src); do grep -c 'fmt::Display for\|defmt::Format for' $f; done` |
| Ways to obtain a peripheral | **3 idioms**: `new` (31), `take` (6), `new_at` (6) | `grep -rn 'pub fn \(new\|new_at\|take\)' src` |
| Examples proving the drivers | **47**, one per instrument, none of them on docs.rs | `ls crates/efr32mg2x-hal/examples/*.rs \| wc -l` |
| What the crate does not do | stated: 5 sections of the README (`Absent: ...`) | `crates/efr32mg2x-hal/README.md` |

## The two defects the first measurement found, both on the front page

1. **The minimal example did not compile.** It imported `Clocks`, `ClockConfig`, `HfxoConfig`, `LfxoConfig`,
   `delay::Delay` and `pac` and used none of them, and declared `let mut board` that was never mutated. Under
   `deny(warnings)` -- which a careful reader has -- it is five errors. Fixed in `templates/readme-hal.tmpl`.

2. **The minimal example could not link.** Its dependency block listed `cortex-m = "0.7"` without
   `critical-section-single-core`, and the HAL deliberately does not choose that provider (a library must not). So
   following the published instructions produced:

       undefined symbol: _critical_section_1_0_acquire

   Fixed by naming the feature and saying why the application owns that choice.

Both were only visible by **building the snippet as a stranger would**, which is why the check is now a script in the
gate: `scripts/check-readme-snippet.sh`, with a `--self-test` that requires a broken snippet to be refused. The HAL
cannot have doctests, so this is the only instrument that can hold the front page true.

## What the numbers say about the floor

A stranger's first ten minutes are now: a snippet that compiles and links, a `Board` that hands out clocks, pins and
a delay, and 25 lines to a blinking LED. That is a usable starting point.

What is still missing for "someone without much doubt":

- **14 of 17 error types cannot be printed.** A caller in a product logs with `defmt`; an error that does not
  implement `Format` cannot be logged at all, and one without `Display` cannot be `expect`ed with a useful message.
  This is the cheapest, highest-value fix in this file, and it is mechanical.
- **No examples in the API docs.** 53 documented examples across 466 functions is 11%, and because the crate cannot
  be doctested they are prose a reader has to trust. The honest options are: point each module's documentation at
  its `examples/hal_*.rs` instrument (a link that cannot rot, because the file is compiled by the gate), or accept
  the gap in writing.
- **Three idioms for one act.** `new` from the `Board`, `new_at` from a clock frequency, `take` on the singleton.
  `new_at` exists because `FrozenClocks` was unreachable after `Board::take` -- a workaround for an API defect that
  is now spread across six modules. Either the defect is fixed at the source or the workaround is documented as the
  way in, once, in the README.

## What is *not* a usability defect

The README's five "Absent:" sections are the opposite of a defect: a 0.1.0 that names what it does not do is
publishable, one that is silently partial is not. The same is true of the LFXO refusal and of I2C/SPI being
master-only -- provided each is stated where a reader looks first.
