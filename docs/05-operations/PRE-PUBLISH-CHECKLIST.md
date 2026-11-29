# Pre-publish checklist

**One entry per defect that has already been through here.** Each line states what is checked and which case forced
it to exist — a check with no history is the first one somebody deletes for looking excessive.

It runs with:

```bash
bash scripts/pre-publish.sh                 # by default: crates/efr32mg2x-pac
bash scripts/pre-publish.sh crates/<other>  # any crate in the workspace
```

And checks 1, 6, 7 and 8 also run in `scripts/gate.sh`, therefore **in CI**, on every push.

| # | Check | Why it exists |
|---|---|---|
| 1 | `gate.sh`: build, clippy, fmt, host tests, all examples | the gate had to pass before a commit; it now also applies before a publish |
| 2 | `cargo publish --dry-run` reaches "aborting upload due to dry run" | the dry-run compiles the package and **never reads it**; a failure here is fatal, but passing here proves nothing |
| 3 | `check-publishable.py`: identity, links, every `include_str!` target | a README pointing at a `docs/PHASE2_PLAN.md` that does not exist has already been published; and an `include_str!` outside the package only blows up in the build of whoever downloads it |
| 4 | `.crate` size < 10 MB | it is the crates.io limit; an `svd/` or a PDF inside the package goes past it without anyone noticing |
| 5 | no path from this machine in the package (`/projects`, `/root`, `/tmp`, `_tmp`) | an absolute path compiles here and nowhere else |
| 6 | `check-readmes.py`: every README — links resolve, named paths exist | the documentation index pointed at `STATUS.md`, `PLAN.md`, `BACKLOG.md` and `LOG.md`, all deleted |
| 7 | generated files identical to their generators: README, `examples.md`, `ble_config.rs`, the modules' `//!` | a generated file that drifts is a lie with a build; `gpio_s`/`gpio_ns` tied across 173 modules produced a different order in CI and in `--check` |
| 8 | **the README example compiles in an empty crate** | `0.1.0` was published with `use panic_halt as _;` and without `panic-halt` in the dependencies: `unresolved import panic_halt`. Every other check reads the crate; none read the pair (Cargo.toml, program) that the reader copies |
| 9 | the dependency list covers what the example imports (derived from the body, not written by hand) | it is the same defect as 8, seen from the side that stops it from coming back |
| 10 | `memory.x` with `ORIGIN = 0x08006000` | the first 24 KiB belong to the Gecko bootloader; an image at `0x08000000` bricks the board |
| 11 | the README install line states the version being published | the README announced `0.1.0` with features from another version |
| 12 | the version is not yet on crates.io | a published version is immutable; publishing is irreversible |
| 13 | commit identity and message name a person, not a tool | 35 commits in one repository went out with `Hermes Agent` as the author |
| 14 | **express order** | «NÃO HÁ PUBLICAÇÃO SEM ORDEM EXPRESSA» — the script prints `Publishing still needs an express order` and never uploads anything |
| 15 | `cargo doc` with `-D warnings`, for the target and `--cfg docsrs` that `[package.metadata.docs.rs]` declares | nothing built the documentation, so its landing page — the first thing `cargo add` shows — was never checked. When this step was added it found eight warnings and a module list naming two modules that no longer exist while missing nineteen that do |
| 16 | `check-crate-doc-modules.py`: the front page's module list equals the crate's `pub mod` set | rustdoc catches a link to a module that is gone; it cannot catch a module that exists and is simply absent from the list, because there is no broken link to warn about |

## What the script deliberately does not do

- **It does not publish.** Not even with everything green: green is a necessary condition, not the authorization.
- **It does not fix.** A check that repairs things by itself hides the fault that made it fire.
- **It does not loosen.** If a check fails on legitimate work, the check is fixed with the reason written beside it — as
  with `OUT_DIR/bindings.rs` and the `?v=2` of the badges — and the criterion is never lowered so that the work passes.
