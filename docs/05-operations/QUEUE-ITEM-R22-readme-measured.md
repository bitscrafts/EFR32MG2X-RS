# Queue item R22 -- the README says, per module, what is measured on the board and what is not

**Objective.** the README says, per module, what is measured on the board and what is not.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The README makes claims a reader takes as facts, and at least one is not true: the LDMA/microphone path is described as
working. A claim that is not marked as unmeasured is read as measured.

## Requirements

R1 -- a per-module column of state.
Worked example: the module table carries a `measured` column whose values are exactly `board`, `host`, `none`, and each
`board` row names the example and the record it produced.

R2 -- the unmeasured paths say so.
Worked example: the microphone/LDMA section says `not measured on this board` and names what would measure it.

R3 -- the README stays generated where it is generated.
Worked example: `python3 scripts/gen-crate-readme.py --all --check` exits 0 after the edit.

## Files

`crates/efr32mg2x-hal/README.md`, `crates/efr32mg2x-hal/docs/`, `scripts/gen-crate-readme.py`.

## TDD contract

| test | input | expected output |
|---|---|---|
| the column exists | the module table | every row has one of `board`, `host`, `none` |
| a `board` row names its proof | each `board` row | an example name and a record |
| generation check | `gen-crate-readme.py --all --check` | exit 0 |

## Exit criteria

- [ ] `python3 scripts/gen-crate-readme.py --all --check`
- [ ] `! grep -ni 'microphone.*work' crates/efr32mg2x-hal/README.md`
- [ ] `grep -c '| board' crates/efr32mg2x-hal/README.md`

## Guardrails

- Do NOT mark a module `board` without naming the record that proves it.
- Do NOT hand-edit a generated section: change the template and regenerate.
- Do NOT remove a module from the table to avoid the work.
