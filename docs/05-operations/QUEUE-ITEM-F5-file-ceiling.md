# Queue item F5 -- a file-length ceiling enforced by a check with a self-test, and a shrink-only list

**Objective.** a file-length ceiling enforced by a check with a self-test, and a shrink-only list.

Six sections, per `QUEUE-METHOD.md` section 3.

## Overview

`board/mod.rs` reached 1636 lines and 58 public methods before it was split into eight pages on 2026-11-29. Nothing stopped
it: no check counts lines, so the only thing that catches a file growing to four thousand lines is a person noticing. The
constraint this item exists for is the one measured that day -- a file that large is not read, it is searched, and a
reviewer approves it without reading it.

## Requirements

R1 -- a checker that reports every file above the ceiling.
Worked example: `python3 scripts/check-file-size.py` lists `path<TAB>lines` for each file over the limit and exits 1;
a tree where every file is under the limit exits 0 with `PASS  file size: no file over 400 lines`.

R2 -- a violation list that may only shrink.
Worked example: a file is over the limit and is listed in `scripts/file-size-allowlist.txt` -> exit 0 with
`PASS  file size: N file(s) still over the ceiling`. Remove a line without shrinking the file -> exit 1.

R3 -- the check can fail, and that is proven.
Worked example: `--self-test` builds a temporary tree in `mktemp -d`, writes a file of 401 lines and a list without it,
expects exit 1; then the same file with the list entry, expects exit 0. It exits 0 only when both controls agree.

## Files

`scripts/check-file-size.py` (to be created), `scripts/file-size-allowlist.txt` (to be created),
`scripts/gate.sh`, `docs/05-operations/QUEUE-ITEM-F5-file-ceiling.md`.

## TDD contract

| test | input | expected output |
|---|---|---|
| over the limit, unlisted | a 401-line file | exit 1, the file named |
| over the limit, listed | the same file plus its line in the allowlist | exit 0, `N file(s) still over the ceiling` |
| under the limit | the same file at 400 lines | exit 0, `no file over 400 lines` |
| self-test | `--self-test` | exit 0, both controls printed as PASS |

## Exit criteria

- [ ] `python3 scripts/check-file-size.py --self-test`
- [ ] `python3 scripts/check-file-size.py`
- [ ] `grep -q 'check-file-size' scripts/gate.sh`

## Guardrails

- Do NOT raise the ceiling to make the tree pass, and do NOT add an entry to the allowlist for a file this item did not
  touch. The list exists to shrink.
- Do NOT touch `crates/` in this item. It is a check, not a refactor.
- Do NOT delete anything: an offending file is listed, not moved.
