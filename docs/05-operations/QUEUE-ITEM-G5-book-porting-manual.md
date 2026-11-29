# Queue item G5 -- the book becomes the porting manual: a sequence a stranger can follow on a new platform

**Objective.** the book becomes the porting manual: a sequence a stranger can follow on a new platform.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The goal set for the book is a calm, standardised porting recipe -- including for an implementer that is an LLM. Today it
describes this implementation; it does not tell a stranger what to do first on a new part.

## Requirements

R1 -- an ordered sequence.
Worked example: the sequence names, step by step, what to read first (the reference manual's clock and pin chapters), what
to write first (the clock tree), and what proves each step on the bench.

R2 -- each step carries its proof.
Worked example: `step 3 -- the core runs at the declared frequency: measure with a delay of 1000 ms and a stopwatch, five
times, and the mean has to be within 1%`.

R3 -- the traps are named with their symptom.
Worked example: `writes are dropped while the block comes up` -> `the configuration reads back as zero`.

## Files

`docs/06-book/`.

## TDD contract

| test | input | expected output |
|---|---|---|
| the sequence | the porting chapter | numbered steps, each with a proof |
| a trap | each one | a symptom and a cause |
| the check | `scripts/check-book.py` | exit 0 |

## Exit criteria

- [ ] `python3 scripts/check-book.py`
- [ ] `grep -c '^### Step' docs/06-book/*.md`
- [ ] `! grep -rn 'TODO' docs/06-book/`

## Guardrails

- Do NOT write a step this repository has not done: mark it as untried.
- Do NOT assume the reader has this repository open.
- Do NOT rename the existing chapters.
