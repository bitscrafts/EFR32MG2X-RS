# Queue item F6 -- the accented character is the second signal of the language rule, enforced with a near-miss control

**Objective.** the accented character is the second signal of the language rule, enforced with a near-miss control.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The repository is English-only and a word list is a sample of a language, not the language. A line that says
`the façade carries the load` passes every word-list check because `facade` is not in any list of forbidden words -- it is
Portuguese-flavoured English. The second signal is the accented character: English prose in this repository carries no accented letter -- no `a` with a
tilde, no `e` with an acute, no `c` with a cedilla -- outside a quoted passage, and a quote is marked with the existing
`language-ok:` marker on the same line.

## Requirements

R1 -- a checker for the accented character in source and docs.
Worked example: a comment line in Portuguese, carrying a tilde, -> reported with `path:line` and the offending character;
exit 1.

R2 -- a marked line is allowed.
Worked example: a line carrying `language-ok: quoting the vendor note` on the same line -> not reported.

R3 -- the near-miss control.
Worked example: the English loanword written with a cedilla, and no marker, -> reported (it carries the accent); the same
word written plainly -> not reported. The control is what proves the check reads the accent and not a word list.

R4 -- the fixtures are built, not typed.
Worked example: the self-test writes its samples from escapes (`\u00e3`, `\u00e9`, `\u00e7`), so the test that refuses
an accent does not itself carry one and does not become the first thing the check finds.

## Files

`scripts/check-accent.py` (to be created), `scripts/gate.sh`, `docs/05-operations/LANGUAGE-POLICY.md`.

## TDD contract

| test | input | expected output |
|---|---|---|
| accented, unmarked | a Portuguese line built from escapes | exit 1, the line named |
| accented, marked | the same line plus `language-ok: example` | exit 0 |
| near miss | the loanword, cedilla and no marker | exit 1 |
| control | `the facade carries the load` | exit 0 |
| self-test | `--self-test` | exit 0, all four cases PASS |

## Exit criteria

- [ ] `python3 scripts/check-accent.py --self-test`
- [ ] `python3 scripts/check-accent.py`
- [ ] `grep -q 'check-accent' scripts/gate.sh`

## Guardrails

- Do NOT broaden this into a spell checker, and do NOT add a word list.
- Do NOT edit prose to pass: a real accented quote gets the `language-ok:` marker, not a rewrite.
- Do NOT touch `crates/` beyond what the check reports.
