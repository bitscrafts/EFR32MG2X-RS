# The shape of a module in this crate

One module, one directory. Every module declared in `src/lib.rs` is a directory with the same name, and the directory
says what is in it:

    <module>/
        mod.rs          the driver: the type that owns the peripheral, and the methods a product calls
        types.rs        the module's public types, when it has more than a handful
        traits.rs       the traits it defines or implements, when it has any
                        (skeleton: `scripts/templates/traits-module.tmpl`)
        README.md       the module page: what it guarantees, what it does not, what was measured

Until 2026-11-29 the crate had two shapes for the same thing: seventeen modules were directories, and fourteen were a
single `src/<module>.rs` beside a `<module>/` folder that held nothing but a README. On a file browser that folder reads
as an empty module, and the code looks missing when it is one directory up. Both shapes are now the one above; the move
was `git mv src/<module>.rs src/<module>/mod.rs`, and no `crate::<module>` path changed.

The threshold for `types.rs` is four public structs or enums, counted from the source (`^pub (struct|enum)`). Below it the
types live in `mod.rs` and the module reads faster than it would with three files open. `pin` was the first module to cross
it (five types, `mod.rs` 521 lines and `types.rs` 84). `bus` turned out to hold three types and one declared trait, so the
rule gave it `traits.rs` for `I2cBus` and left its types where they were -- a measurement that corrects a guess is worth
more than a rule that is satisfied by moving code around. `dma` keeps its types in `types.rs` and now keeps
`TransferElement` and the six integer implementations in `traits.rs`.

`README.md` is not optional: `cargo doc` renders `//!` from `mod.rs`, and the README is what a reader gets from the file
browser, from the crate's index on a code host, and from a search result. A module whose README is missing is a module
nobody lands on.
