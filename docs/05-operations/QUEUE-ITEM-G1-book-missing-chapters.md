# Queue item G1 -- the book's missing chapters are the HAL modules that already exist and are already measured

**Objective.** the book's missing chapters are the HAL modules that already exist and are already measured.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

The book has gaps where the HAL has modules that are finished and measured: the four communication/peripheral chapters
exist as placeholders. A placeholder is worse than a missing chapter, because the table of contents says the work is done.

## Requirements

R1 -- each of the four chapters has a real body.
Worked example: the I2C chapter states the two masters, the pins, the defect that closed on 2026-11-23 with its record,
and one code excerpt that compiles.

R2 -- every claim in a chapter names its source.
Worked example: a sentence about the timing carries the reference manual page or a `docs/` path; a sentence that cannot is
removed.

R3 -- the chapter is in the table of contents and the index.
Worked example: `docs/06-book/` index lists it and the build sees it.

## Files

`docs/06-book/`, `docs/INDEX.md`, `docs/TOC.md`.

## TDD contract

| test | input | expected output |
|---|---|---|
| no placeholder | each chapter file | body longer than the heading block, no `TODO` |
| sources named | each claim | a page or a `docs/` path |
| index | `docs/INDEX.md` | the chapter listed |

## Exit criteria

- [ ] `! grep -rn 'TODO' docs/06-book/`
- [ ] `python3 scripts/check-book.py`
- [ ] `grep -c '06-book' docs/INDEX.md`

## Guardrails

- Do NOT write a chapter about something this repository has not measured: say it is unmeasured.
- Do NOT invent a reference page number.
- Do NOT restructure the book.
