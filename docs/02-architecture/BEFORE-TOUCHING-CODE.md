# Before touching code

A checklist for whoever is about to change this repository — a person, an agent, or an LLM with a tool loop. It exists
because every expensive mistake in this tree had the same shape: the change was reasonable, and the conditions for making
it had not been read.

The rule is the same one the rest of the repository follows: **nothing here is a principle without a file and a command.**
If a line below has no command, it is not a rule, it is advice, and advice loses to a deadline.

---

## 1. Read what loads without being asked

| file | why | command |
|---|---|---|
| `AGENTS.md` | the workspace rules: never act for the operator, never use his accounts, never delete | `sed -n '1,40p' AGENTS.md` |
| `CLAUDE.md` | the project rules: language, identity, gate, dispatch, resume | `sed -n '1,40p' CLAUDE.md` |
| `docs/02-architecture/BEFORE-TOUCHING-CODE.md` | this file | `test -f` it |
| `docs/03-development/PRODUCTION-READY-QUEUE.md` | what is open, and what closes each row | `grep -c '^### ' docs/03-development/PRODUCTION-READY-QUEUE.md` |

A rule that lives only in a document that nobody opens is a rule that will be broken, and the person who breaks it is
usually the one who wrote it. That is why these four are named here and checked there.

## 2. Know the standard before producing an artefact

| artefact | standard | check |
|---|---|---|
| a module's shape | `crates/efr32mg2x-hal/src/README.md` | `python3 scripts/check-module-readme.py --self-test` |
| a module's page | `scripts/templates/readme-module.tmpl` | `python3 scripts/check-module-readme.py` |
| a crate's page | `scripts/templates/readme-hal.tmpl`, `readme-pac.tmpl` | `python3 scripts/gen-crate-readme.py --all --check` |
| prose in any language | `scripts/check-language.sh`, budget `scripts/language-budget.txt` | `bash scripts/check-language.sh` |
| a path in prose or code | every address must resolve | `python3 scripts/check-dead-paths.py --self-test` |

## 3. Decide the layer before writing the first line

The question is not "where does this code go" but "who owns the knowledge this code encodes":

- a **register** write belongs to the HAL, and the HAL names no board, no pad, no product;
- a **pad, a rail, a board clock** belongs to the BSP;
- **policy** — a threshold, a state machine, a bit of arithmetic — belongs in a `*-core` library the host compiles, and
  the library is never published; the hardware crate includes its source by `#[path]` so there is one copy of the bytes;
- an **instrument** — logging, the mailbox, the scope trigger — belongs where the measurement happens and nowhere else.

`bash scripts/check-hal-layering.sh` measures the boundary that exists today: 44 of 52 HAL examples still call `Board`, and
the allowlist may only shrink.

## 4. Measure before changing, and name what will prove it

Before an edit: what does the tree do **now**? Run the instrument, not the memory. After the edit: name the check that
fails without the change and passes with it. A change that cannot be distinguished from no change is not a change, and a
green gate over a broken live path certifies the defect it was meant to catch.

The order that works: measure, write the check, watch it fail, make the change, watch it pass, then commit.

## 5. Conduct, for a human or a model

- **Never act in the operator's name.** Decisions, commitments, messages to third parties and deliveries are his. Draft,
  show, wait. Never use his accounts without an explicit request in the same conversation.
- **Never delete.** Move to `_trash/<name>-<epoch>/` and say where it went.
- **Never rewrite published history** without his explicit decision.
- **Never commit with a red gate**, and never commit with a tool name in the author or the message.
- **Never fabricate a result.** If a tool fails, say so and try another route; an invented measurement is worse than a
  blocker, because the blocker is visible.
- **One variable per diagnosis**, and a control in the other direction. When the test disagrees with production, suspect
  the test first.
- **Stop and ask** when the request would require destroying something pre-existing, or when two rules genuinely conflict.

## 6. The mechanical minimum, in one command

```bash
bash scripts/gate.sh
```

It runs forty-nine pass points and twenty-five checks with self-tests. A change that cannot pass it is not ready, and no
argument about intent survives the verdict.

## 7. What this checklist is worth

Nothing, unless it is read. It is checked by `scripts/check-preflight.py`, which verifies that every file and command
named above still exists and still answers — so that a checklist which has rotted away fails the gate instead of quietly
certifying the next change.
