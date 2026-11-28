# The analysis loop — how doubts become work

Written down because it was agreed in conversation on 2026-11-28 and a rule that lives only in a conversation is a rule
the next session re-derives from scratch. The operator's words: *«vamos acumulando duvidas em uma lista e apos alguns
items passamos para a analise do opus! nao menos que 6 items!»*

## The loop

1. **Work does not stop to ask.** A doubt met while implementing goes into `PROBLEM-LIST-FOR-ANALYSIS.md` with what was
   measured, what is suspected, and what would settle it -- and the implementation carries on. A question that halts the
   work costs a day; a question written down costs a paragraph.
2. **The list is not the queue.** `PRODUCTION-READY-QUEUE.md` is what is being done, in order, with evidence per row.
   The list is what is *unsettled*: the things a competent outsider should look at rather than the next thing to type.
   An item moves from the list to the queue only when the analysis closes it -- and it moves with its evidence.
3. **Six items, then a pass.** When the list holds **at least six** items that are new since the last pass, the list is
   handed to an outside review (today: Opus, with `docs/04-reference/PRODUCTION-READINESS-REVIEW-2026-11-28.md` as the
   previous pass for continuity). Fewer than six, keep accumulating: one doubt is an opinion, six are a pattern, and a
   review of one item spends a session to say what a paragraph would.
4. **New means new.** Items already answered by a previous pass are not re-counted. An item that the last pass raised
   and that work has since resolved moves to the queue (or gets a `**resolved**` mark in place); it does not sit in the
   list propping up the count.

## What counts as an item

An entry with a `## Pn — title`, a severity, what was measured, and what would settle it. A sentence without a
measurement is a suspicion and is welcome -- as long as it says so. Two entries that are the same defect at two layers
count as one; two entries that would be fixed by different decisions count as two.

## State at the moment of writing

- The list holds **P1 – P16**.
- Since the last outside pass (2026-11-28, 34 findings) the new items are **P14** (where the parts live), **P15** (a
  binary that cannot link without a critical-section provider) and **P16** (the source tree is organised by accident).
- **Three of six.** No pass is dispatched; the next three doubts go into the list first.
- Nothing on this list is dispatched, published or sent by an agent. The list is a document until the operator calls the
  pass, and the package stays `publish = false` in every manifest in the meantime.

## Why the package is not publishable, in one place

Stated by the operator on 2026-11-28 -- *«essas situações so reforçam que o pacote nao pode ser publicado!»* -- and it is
the correct reading. The blocking facts, each with the row that owns it:

| what | where |
|---|---|
| error types a product cannot print | R24 -- closed for `Display`, wording open |
| the source tree organised by accident (five categories, two module conventions) | P16 |
| the chip crate still carrying five part drivers and a 1 647-line board | P14, R20 |
| a refusal path never driven on the bench | P1, R5 |
| one handshake that never completes, measured and unexplained | P3 |
| something wakes the part with nothing armed | P5, R26 |

Publication is a claim that a stranger can use the crate without asking; none of the rows above is closed, so the claim
cannot be made. The manifests keep `publish = false` and `scripts/check-publishable.py` keeps refusing.
