# Queue item G7 -- the means have outgrown shell, and the option taken is documented with its cost

**Objective.** the means have outgrown shell, and the option taken is documented with its cost.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The gate is a shell script that grew: each check arrived as another line. The options (`cargo xtask`, a Python driver, the
shell kept) have costs and the repository has not written them down, so the next check is added to whichever is closest.

## Requirements

R1 -- the options with their cost.
Worked example: `docs/05-operations/GATE-TOOLING.md` compares `xtask`, a Python driver and the shell on: compile time,
what a developer can run without cargo, and what a reviewer can read.

R2 -- one option is chosen.
Worked example: the document ends with `chosen: <option>` and one paragraph on why the others lose.

R3 -- the gate is not left half-migrated.
Worked example: either the chosen tool exists and `scripts/gate.sh` calls it, or the document says `kept: shell` and the
gate is unchanged.

## Files

`docs/05-operations/GATE-TOOLING.md` (to be created), `scripts/gate.sh`.

## TDD contract

| test | input | expected output |
|---|---|---|
| the document | the options | each has a cost, and one is chosen |
| the gate | `scripts/gate.sh` | consistent with the choice |
| the check | `scripts/check-gate-tooling.py` | exit 0 |

## Exit criteria

- [ ] `test -f docs/05-operations/GATE-TOOLING.md`
- [ ] `grep -q 'chosen:' docs/05-operations/GATE-TOOLING.md`
- [ ] `bash scripts/gate.sh`

## Guardrails

- Do NOT migrate the gate in this item: choose, document, and leave the migration to its own item.
- Do NOT remove a check to simplify the gate.
- Do NOT add a dependency without naming its version.
