# Queue item G8 -- every practice in this repository becomes a written, checkable rule, for a human and for an LLM

**Objective.** every practice in this repository becomes a written, checkable rule, for a human and for an LLM.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The practices exist as commits, scripts and habits. A rule that lives only in a conversation is a rule that gets broken --
the commit-author rule was broken 35 times for exactly that reason. This item turns each practice into a line with the
command that checks it.

## Requirements

R1 -- one line per practice, with three fields.
Worked example: `| rule | file it lives in | the command that checks it |`, and a practice with no command says `none` and
why.

R2 -- the ones with a command are in the gate.
Worked example: a practice whose command exists is referenced by `scripts/gate.sh`.

R3 -- the document is generated or checked.
Worked example: `scripts/check-practices.py` fails when a practice named in the document has no file.

## Files

`docs/05-operations/PRACTICES.md` (to be created), `scripts/check-practices.py` (to be created), `scripts/gate.sh`.

## TDD contract

| test | input | expected output |
|---|---|---|
| a practice without a file | a row naming a missing path | exit 1, the row named |
| a practice with a command | a row pointing at a gate script | exit 0 |
| the gate | `scripts/gate.sh` | the check is called |

## Exit criteria

- [ ] `python3 scripts/check-practices.py --self-test`
- [ ] `python3 scripts/check-practices.py`
- [ ] `grep -q 'check-practices' scripts/gate.sh`

## Guardrails

- Do NOT write a rule the repository does not follow: a rule nobody follows teaches that rules are optional.
- Do NOT claim a command checks a rule it does not check.
- Do NOT edit `AGENTS.md` in this item.
