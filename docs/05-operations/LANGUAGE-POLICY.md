# Language policy -- English only, in the whole repository

**The rule.** Everything that lands in this tree is English: identifiers, comments, documentation, the strings the
firmware prints, test names, commit messages and file names. There is no file it does not cover.

The conversation with the operator is Portuguese, and what is delivered to him is Portuguese. The repository is not the
conversation. These two things were confused for months, which is why this document exists.

**Why it is a rule and not a preference.** A claim written in a language the reader cannot read cannot be verified, and
everything this project claims -- "the gate passes", "108 host tests", "the record is `adv=0 name=9b gatt=0 ll=22`" --
rests on being verifiable by whoever comes next. A measurement recorded in Portuguese asks the next reader to trust it
instead of checking it, which is the one thing this repository does not accept.

## The third exemption, and why it is counted

An identifier that belongs to another repository cannot be translated here: the field is declared in
`dosimetro-mg24/src/modelo.rs`, and renaming it in `apps/dosimeter-ble` would not translate anything -- it would break
the dependency. Those lines say so in the line:

    // language-ok: <a reason of at least ten characters>   (an example: this line is not counted)

`scripts/check-language.sh` removes such a line from the count **and counts the exemption instead**, printing it in the
verdict: `(1 identifier line(s) owned by another repository)`. A pragma with no reason, or with fewer than ten
characters, exempts nothing and the line keeps its markers -- the exemption fails in the direction that keeps the debt
visible. The number is in the verdict so that it cannot become the quiet way to pass.

## The two exemptions, and why they are about evidence rather than language

1. **A quotation stays in the words that were spoken.** The operator's sentences, inside guillemets («...»), and
   anything reproduced verbatim from a vendor, a datasheet or a device.
2. **`_trash/` is not read.** Parked files are parked, not published.

The first exemption is the one that gets argued about, so it is worth being exact. Translating a quotation makes it a
paraphrase, and a paraphrase cannot be checked against what was actually said. When the record is that the operator
wrote «nao ha publicacao ate que eu diga», an English rendering says what *we* think he meant; the guillemets are the
difference between evidence and an interpretation of it.

The same reasoning covers the device. `«antes=0x6a erro=1 depois=0x6a wr=1 rd6=1 nz=1 volta=0x40»` is what the mailbox
printed on 2026-11-23; the firmware's labels are `before=`, `error=`, `after=`, `cycle=` today, and both forms appear
together so the record and the current code agree. Rewriting the quotation would make the document say that a run
printed something it never printed.

## The instrument

`scripts/check-language.sh`, run by the gate on every commit. It reads every `.md`, `.sh`, `.py`, `.toml`, `.rs`,
`.yml` and `.tex` file, strips quotations with a slurp (`perl -0777`), and counts **Portuguese-only markers** -- accented
forms («não», «está», «é») and words that are unmistakably Portuguese («ficheiro», «sessão», «página», «nunca»).

Three decisions in that description were paid for:

- **Markers, not a language detector.** A detector is a judgement that can be argued with; a list of words is a count.
- **Word boundaries.** Without `\<` and `\>`, the PAC's generated enum `Dtdas` matched the marker «das» and produced
  146 false findings. A check that is wrong about one file in five makes the real findings look negotiable.
- **A slurp, not `sed` line by line.** A quoted note that runs to three lines closes its guillemet on the third, so a
  line-oriented stripper never matches the pair and counts the whole note as prose. The exemption looked broken while
  being correct.

The list was widened once, and the widening is worth recording: it used to count 26 markers, and 30 Portuguese-only
words were missing from it -- «falha», «trabalho», «linha», «estado», «valor», «bloco». The count jumped from 686 to 935 in
one step, and none of that jump was new debt: it was debt the instrument had been certifying as clean, including a
shell script whose messages ("item continues in the queue", "mark restored") had never been counted at all. The ceiling
was raised that one time, in the same commit as the note explaining why, and only falls from there.

The first version of this check counted **accented characters only** and declared the library sources clean. Portuguese
written without accents -- `«nao»`, `«e'»`, `«so'»`, `«esta'»`, `«nucleo»` -- is abundant here and the regex saw none of it, so
`src/clock/clocks.rs` was certified clean with seven Portuguese comment lines still in it. A check whose input is not the
real thing turns a defect into a certified one.

## The ratchet

`scripts/language-budget.txt` holds a ceiling, and **the count may only fall**. Any commit that raises it fails the
gate, so a translation that brings a debt down has to lower the ceiling in the same commit, and no session can quietly
add Portuguese back.

Current state (measured by the check itself, not asserted):

    2026-11-28, when the ratchet was introduced   1328 markers
    published surface (crates/*/src, READMEs)        0    -- the part a consumer reads
    docs/04-reference                                0    -- what the crate READMEs cite
    HANDOFF.md                                       0    -- what the next session reads first
    whole tree, tracked files only                 888    -- 50 files

**The ratchet refused its own author on the first commit that introduced it**, and it was right to. That commit carried
this policy plus the rule in `CLAUDE.md`; the policy names the marker words themselves -- «não», «está», «ficheiro» -- and
wrote them without guillemets, so the count went 888 -> 896 and the gate stopped the commit. The gate was measuring the
committed tree, the policy was adding prose to it, and the prose happened to contain the words being counted. The fix was
the rule applied to itself: a document that names a marker is quoting it, so it says so.

The remaining debt is concentrated, which is what makes it payable:

    crates/efr32mg24-rail-sys/examples/rail_ieee802154_tx.rs   134
    scripts/queue-run-once.sh                                   97
    docs/05-operations/QUEUE-ITEM-B10-ieee802154-sys.md         68
    crates/xiao-mg24-bsp/examples/embassy_driver_systrc.rs      61
    docs/05-operations/PRE-PUBLISH-CHECKLIST.md                 52
    apps/dosimeter-ble/src/main.rs                              51
    docs/03-development/SPEC-DOSIMETER-MG24.md                  49
    scripts/test-queue-run-once.sh                              47
    docs/05-operations/BOND-DATABASE-FAILURES.md                46

Nine files hold 605 of the 888, and every one of them is internal: an example whose comments describe registers, the
queue runner's own prose, and the queue's item documents. Nothing a consumer of the crate reads is left.

The surface went first on purpose: a consumer of the HAL sees the published crate and its README, and a reader deciding
whether to trust this work reads the reference documents and the handoff. What remains is internal record -- queue
documents, scripts, and the dosimeter application -- and it falls the same way: one file, one commit, budget lowered.

**The sibling repository `efr32mg2x-examples` is measured the same way, and is at 0** -- sixty examples written in
English, which is why the rule could be applied here without renegotiating it.

## When writing anything new

English, from the first line. A file written in Portuguese is not a debt to be paid later; it is a violation that the
budget would have to be raised to admit, and the gate refuses that.
