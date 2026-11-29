#!/usr/bin/env bash
# Refuses Portuguese prose in this repository.
#
# The rule is the operator's, verbatim: "NADA em portugues, apenas em ingles e' permitido". It is a rule about the
# repository, not about the conversation: the conversation with the operator is in Portuguese, the deliverables sent to
# him are in Portuguese, and every line that lands in the tree is English.
#
# Two exemptions, both about evidence rather than language:
#
#   1. A quotation of the operator inside guillemets («...») is kept in the words he used. Translating a quotation makes
#      it a paraphrase, and a paraphrase cannot be checked against what he said.
#   2. `_trash/`, `_tmp/`, `.archive/` and `target/` are not read: parked and generated files are not published, and
#      counting them made the number move with whatever a session happened to be doing.
#
# The word list is deliberately Portuguese-only markers, not a language detector: words like "a", "e", "para" and "com"
# either collide with English ("a", "e" as in e-mail) or appear inside code samples. The markers below are accented or
# unmistakably Portuguese, so a hit is a sentence, not a coincidence.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

# Markers chosen for zero false positives in this tree: accented forms, and words that are Portuguese only.
# `\<` and `\>` are word boundaries, and they are not decoration: without them `Dtdas`, a generated enum name in the
# PAC, matched the marker `das ` and put twenty false findings into a count of forty-four. A check that is wrong about
# one file in five is worse than no check, because it makes the real findings look negotiable.
MARKERS='\<não\>|\<são\>|\<está\>|\<é\>|\<à\>|\<às\>|\<dos\>|\<das\>|\<uma\>|\<isso\>|\<pelo\>|\<pela\>|\<porque\>|\<quando\>|\<também\>|\<já\>|\<ainda\>|\<só\>|\<ficheiro\>|\<árvore\>|\<página\>|\<próprio\>|\<número\>|\<dúvida\>|\<regra\>|\<parada\>|\<feito\>|\<sessão\>|\<nada\>|\<muito\>|\<cada\>|\<depois\>|\<antes\>|\<sempre\>|\<nunca\>|\<agora\>|\<então\>|\<assim\>|\<falha\>|\<falhou\>|\<marcação\>|\<nenhum\>|\<nenhuma\>|\<reposta\>|\<ficou\>|\<rádio\>|\<memória\>|\<contador\>|\<espera\>|\<tarefa\>|\<trabalho\>|\<bloco\>|\<caminho\>|\<primeiro\>|\<segundo\>|\<coisa\>|\<linha\>|\<valor\>|\<campo\>|\<texto\>|\<parte\>|\<lado\>|\<nome\>|\<estado\>|\<hoje\>|\<lote\>|\<disparo\>|\<parado\>|\<nao\>|\<estao\>|\<nucleo\>|\<funcao\>|\<versao\>|\<codigo\>|\<memoria\>|\<pagina\>|\<quando\>|\<porque\>|\<tambem\>|\<depois\>|\<antes\>|\<sempre\>|\<nunca\>|\<agora\>|\<entao\>|\<assim\>|\<cada\>|\<isto\>|\<isso\>|\<aquilo\>|\<mais\>|\<menos\>|\<muito\>|\<pouco\>|\<onde\>|\<quem\>|\<qual\>|\<entre\>|\<sobre\>|\<ainda\>|\<numa\>|\<pelo\>|\<pela\>|\<pelo\>|\<foi\>|\<tem\>|\<temos\>|\<deve\>|\<pode\>|\<placa\>|\<placas\>|\<leitura\>|\<leituras\>|\<dados\>|\<valores\>|\<tempo\>|\<obter\>|\<fazer\>|\<podem\>|\<devem\>|\<erro\>|\<erros\>|\<falhas\>|\<teste\>|\<testes\>|\<linhas\>|\<pasta\>|\<pastas\>|\<destino\>|\<outros\>|\<outras\>|\<mesmo\>|\<mesma\>|\<nomes\>|\<contagem\>|\<lista\>|\<tamanho\>|\<entrada\>|\<entradas\>|\<saída\>|\<apagadas\>|\<sem_mudanca\>|\<familia\>|\<corpo\>|\<perif\>|\<servicos\>|\<substituidos\>|\<sem_fonte\>|\<por_descricao\>'  # language-ok: the marker list itself
# `todo`, `toda`, `todos`, `todas` are Portuguese AND `TODO` is the universal English marker. Counted case-sensitively,
# separately: with `grep -i` the check certified `// TODO: ...` as Portuguese in a dozen files that carry no Portuguese
# at all -- found on 2026-11-29 when six agents independently reported the same false positive.
# The family needs a following delimiter, not just a word boundary: `todo!` is the Rust macro, `todo-md/todo-md` is
# a project URL, and `r"\b(todo!|unimplemented!)"` is a counter's own literal. Portuguese writes `todo o resto`,
# `todas as linhas`, `todo,` -- a space, a punctuation mark, or the end of the line.
MARKERS_LOWER='\<tod(o|a|os|as)\>([[:space:],.;:)]|$)'

hits=0
files=0
allowed=0
report=""

while IFS= read -r f; do
    # Parked and generated files are not published, so they are not measured: `_trash/` (files moved aside), `_tmp/`
    # (scratch), `.archive/` (superseded copies) and `target/`. The list comes from `git ls-files`, so untracked scratch
    # never counted anyway -- this line is the guard for the day one of those directories is tracked, not a fix for a
    # number that moved. Said plainly because I once wrote here that it was: the 792 markers attributed to `_tmp/` were
    # measured with a glob over the working tree, not with `git ls-files`, and the two instruments do not answer the
    # same question.
    case "$f" in _trash/*|_tmp/*|.archive/*|target/*) continue ;; esac
    # The marker list lives in this file, so it cannot be measured by it.
    [ "$f" = "scripts/check-language.sh" ] && continue
    # Only files that carry prose or comments: sources of the tree, not the generated PDF.
    case "$f" in
        *.md|*.sh|*.py|*.toml|*.rs|*.yml|*.tex) ;;
        *) continue ;;
    esac
    # Strip the guillemet quotations before counting: his words stay in his words.
    # Quotations are stripped with a slurp, not line by line: a quoted note that spans three lines has its closing
    # guillemet on the third, and `sed` never sees the pair -- which counted the note as prose and made the exemption
    # look broken. `perl -0777` reads the file as one string, which is what a quotation is.
    clean=$(perl -0777 -pe 's/«.*?»//gs' "$f" 2>/dev/null | tr -d '\000')
    # An identifier that belongs to another repository cannot be translated here: the name is their API. Those lines say
    # so, in the line, with a reason -- `language-ok: <at least ten characters>`. The marker is removed from the count
    # and the exemption is counted instead, so it can be seen; a line that says `language-ok:` with no reason keeps its
    # markers, which is the fail-safe direction.
    ok=$(printf '%s' "$clean" | grep -c 'language-ok: .\{10,\}' || true)
    if [ "${ok:-0}" -gt 0 ]; then
        allowed=$((allowed + ok))
        clean=$(printf '%s' "$clean" | grep -v 'language-ok: .\{10,\}')
    fi
    n=$(printf '%s' "$clean" | grep -ioE "$MARKERS" | wc -l)
    n=$((n + $(printf '%s' "$clean" | grep -oE "$MARKERS_LOWER" | wc -l)))
    if [ "$n" -gt 0 ]; then
        hits=$((hits + n))
        files=$((files + 1))
        report="$report$(printf '  %-56s %4d\n' "$f" "$n")"$'\n'
    fi
done < <(git ls-files 2>/dev/null)

BUDGET_FILE="scripts/language-budget.txt"
budget=$(sed -n 's/^[[:space:]]*\([0-9]\+\)[[:space:]]*$/\1/p' "$BUDGET_FILE" 2>/dev/null | head -1)
[ -n "${budget:-}" ] || budget=0

# `--list` prints the per-file report even when the count is inside the ceiling. Without it the only way to see the
# shape of the debt is to break the ceiling, which is a bad trade: the number is for the gate, the list is for whoever
# has to pay it.
show_list=0
[ "${1:-}" = "--list" ] && show_list=1

# `--markers` prints the two patterns on two lines, so anything that needs to count a single file can ask the instrument
# for its own vocabulary instead of reading it by line number. It did read it by line number -- `sed -n '27p'` -- in
# several briefs, and a line number is a promise that stops being true the next time a comment is added above the list.
if [ "${1:-}" = "--markers" ]; then
    printf '%s\n%s\n' "$MARKERS" "$MARKERS_LOWER"
    exit 0
fi

if [ "$hits" -eq 0 ]; then
    echo "  PASS  language: tracked prose is English ($allowed identifier line(s) owned by another repository)"
    exit 0
fi

if [ "$hits" -le "$budget" ]; then
    echo "  PASS  language: $hits Portuguese marker(s) in $files file(s), within the budget of $budget ($allowed identifier line(s) owned by another repository)"
    [ "$show_list" -eq 1 ] && printf '%s' "$report"
    if [ "$hits" -lt "$budget" ]; then
        echo "        (the tree improved: lower scripts/language-budget.txt from $budget to $hits)"
    fi
    exit 0
fi

echo "  FAIL  language: $hits Portuguese marker(s) in $files file(s), over the budget of $budget ($allowed identifier line(s) owned by another repository)"
printf '%s' "$report" | sort -k2 -nr | head -15
cat <<'EOF'

The rule, and its two exemptions:

  - prose in the tree is English: documents, comments, commit messages, READMEs;
  - a quotation inside «...» keeps the operator's own words, untranslated;
  - a line marked `language-ok: <reason>` carries an identifier owned by another repository, and the exemption is
    counted in the verdict above;
  - `_trash/`, `_tmp/`, `.archive/` and `target/` are not read.

Translate the file, or move what is no longer published to `_trash/` with a one-line reason.

`scripts/language-budget.txt` holds the number of markers the tree is allowed to carry. It is a debt, not a permission:
the number may only go down, and every translation lowers it in the same commit. A budget that can rise is a budget that
will.
EOF
exit 1
