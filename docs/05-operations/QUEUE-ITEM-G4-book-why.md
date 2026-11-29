# Queue item G4 -- the book says why, against esp-hal, nrf-hal and embassy, for the decisions already taken

**Objective.** the book says why, against esp-hal, nrf-hal and embassy, for the decisions already taken.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The book states what the implementation does and almost never why, nor against what alternative. A reader cannot tell a
decision from an accident, and the next platform repeats the same arguments.

## Requirements

R1 -- each named decision carries its alternative.
Worked example: the `FrozenClocks` decision names what esp-hal does instead, quotes it, and states the cost of each.

R2 -- the quote is real.
Worked example: the quoted source carries a path and a line, or a URL and the date read.

R3 -- a decision with no alternative recorded says so.
Worked example: the paragraph says `no alternative was considered` rather than inventing one.

## Files

`docs/06-book/`.

## TDD contract

| test | input | expected output |
|---|---|---|
| a decision paragraph | each one | names an alternative or says there was none |
| a quote | each one | a path or a URL |
| the check | `scripts/check-book.py` | exit 0 |

## Exit criteria

- [ ] `python3 scripts/check-book.py`
- [ ] `! grep -rn 'TODO' docs/06-book/`
- [ ] `grep -c 'esp-hal\|nrf-hal\|embassy' docs/06-book/*.md`

## Guardrails

- Do NOT quote from memory: read the source and put the path or the URL with the date.
- Do NOT claim a comparison this repository has not made.
- Do NOT rewrite chapters that already carry their reasons.
