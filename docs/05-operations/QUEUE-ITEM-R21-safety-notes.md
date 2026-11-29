# Queue item R21 -- every SAFETY note that claims a single store is backed by a measurement or rewritten

**Objective.** every SAFETY note that claims a single store is backed by a measurement or rewritten.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

Several `SAFETY` notes claim that a register write is a single store, which is the reason the code may run in an interrupt.
A claim like that is what a reader trusts instead of checking, and one of them was already wrong: `pin.rs` said `DOUT` had
no set/clear window, and the alias at `+0x1000`/`+0x2000` exists (finding 4, closed by `3c22ec4`). This item makes the
class of claims checkable.

## Requirements

R1 -- a script that lists the claims.
Worked example: `python3 scripts/check-safety-claims.py` prints every `SAFETY` note containing `single store`,
`one store`, `atomic` or `ISR` with its `file:line`, and exits 0 (it reports, it does not judge).

R2 -- each claim cites its evidence.
Worked example: a note carrying `measured:` or a `docs/04-reference/...` path on the same or the next line is `OK`;
a note carrying neither is `UNBACKED` and the script exits 1 with the count.

R3 -- the notes that cannot be backed are rewritten.
Worked example: a note that says the write is one store but the register needs a read-modify-write becomes
`// SAFETY: ... is inside critical_section::with, because the register needs a read-modify-write and the part has no alias`.

## Files

`scripts/check-safety-claims.py` (to be created), `crates/efr32mg2x-hal/src/`, `scripts/gate.sh`.

## TDD contract

| test | input | expected output |
|---|---|---|
| backed claim | a note with `measured:` on the next line | OK |
| unbacked claim | a note with no evidence | UNBACKED, exit 1 |
| the word outside a note | `atomic` in ordinary prose | not reported |
| self-test | `--self-test` | exit 0, the three cases PASS |

## Exit criteria

- [ ] `python3 scripts/check-safety-claims.py --self-test`
- [ ] `python3 scripts/check-safety-claims.py`
- [ ] `grep -q 'check-safety-claims' scripts/gate.sh`

## Guardrails

- Do NOT delete a note to make the count fall. A note without evidence is a claim to fix, not a line to lose.
- Do NOT add `measured:` to a note this item did not measure.
- Do NOT change driver behaviour.
