#!/usr/bin/env bash
# One queue item per invocation. Dispatches the worker, runs the gate, commits only if green.
#
# Why this exists, and why it is a script:
#   a dispatch is the most expensive action in the project; it has to be reviewable before it runs and
#   re-runnable after it fails. An inline command exists only in the terminal's history,
#   and a background shell does not inherit the environment (PATH, cargo, credentials) -- which is why
#   everything it needs is pinned down in here.
#
# Exits:   0 item done and committed | 1 red gate (item stays in the queue) | 2 environment error
#          3 empty queue | 4 the worker produced no work (item stays in the queue)
#          5 three reds in a row, queue stopped (BLOCKED)
#
# The 4 exists so as not to confuse "there was no work" with "the items ran out": a caller that
# treated 3 as the end of the queue would stop the whole line because of a worker that did nothing.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 2
REPO=$(pwd)

QUEUE="$REPO/docs/05-operations/QUEUE.md"
LOG="$REPO/docs/05-operations/QUEUE-RUN-LOG.md"
# Defined here and not further down: `preflight_estatico` excludes this file from the dirty-tree check,
# and it did so while the name was still undefined -- with `set -u` the assignment failed, the variable
# came out empty, and the guard passed on a dirty tree. A guard that fails towards "let it through" is
# worse than no guard: it certifies the thing it was written to catch.
LOG_REL="docs/05-operations/QUEUE-RUN-LOG.md"
STATE="$REPO/_tmp/queue/state.json"
GATE_LOG="$REPO/_tmp/queue/gate.log"
WORKER_LOG="$REPO/_tmp/queue/worker.log"
# The model has NO default value. A default is what picked Gemini and spent
# the quota before the worker even starts. Whoever calls it decides, and says so here.
MODELO="${QUEUE_MODEL:-}"
TECTO_TURNS="${QUEUE_MAX_TURNS:-60}"
# The worker binary is configurable for the same reason as the model: a script that can only be
# run with the real worker cannot be tested. With a stub here, the queue's defects (marking before
# committing, accepting "nothing changed" as work) stay exercisable in a disposable repository.
WORKER_BIN="${QUEUE_PI:-pi}"
MAX_VERMELHOS=3
# One runner per tree. The lock exists because two runners in one tree happened: on 2026-11-18 a
# worker's own log says another worker committed while it was measuring, and nobody was lying.
LOCK="$REPO/_tmp/queue/runner.lock"

mkdir -p "$REPO/_tmp/queue"
export PATH="/usr/local/cargo/bin:$HOME/.cargo/bin:$HOME/.local/bin:$PATH"


# The report comes from here, from what the gate proved -- not from an agent reading files.
# Which is why this script can run with no_agent: no model quota in the path.
report() {
    local id="$1" verdict="$2" sha="$3" status="$4"
    printf 'ITEM      %s -- %s\n' "$id" "$OBJECTIVO"
    printf 'GATE      %s\n' "$verdict"
    if [ -n "$sha" ]; then
        printf 'COMMIT    %s\n' "$sha"
        printf 'FILES\n'
        git show --stat --format='' "$sha" | sed 's/^/          /' | head -12
    else
        printf 'COMMIT    none -- the item stays in the queue\n'
        grep -E '^  FAIL' "$GATE_LOG" | head -3 | sed 's/^ */FAILURES  /'
    fi
    printf 'WORKER    rc=%s, %ss -- %s\n' "$rc_worker" "$segundos" "${ultima_linha:-}"
    printf 'QUEUE     %s items left\n' "$(grep -c '^- \[ \] ' "$QUEUE" || echo 0)"
}

now() { date -u +%Y-%m-%dT%H:%M:%SZ; }

note() {
    printf '%s\n' "$*" >> "$LOG"
}

# --- the first unmarked line is the item of the moment ------------------------------------
line=$(grep -n '^- \[ \] ' "$QUEUE" | head -1 || true)
if [ -z "$line" ]; then
    note "- $(now) **QUEUE EMPTY** -- nothing to do; it is time to plan more items."
    echo "QUEUE EMPTY"
    exit 3
fi
line_number=${line%%:*}
body=${line#*:}
ID=$(printf '%s' "$body" | sed 's/^- \[ \] //' | cut -d'|' -f1 | tr -d ' ')
SPEC=$(printf '%s' "$body" | cut -d'|' -f2 | sed 's/^ *//;s/ *$//')
OBJECTIVO=$(printf '%s' "$body" | cut -d'|' -f3- | sed 's/^ *//')

if [ ! -f "$REPO/$SPEC" ]; then
    echo "ERROR: the item $ID has no spec: $SPEC"
    note "- $(now) **$ID** has no spec ($SPEC) -- queue stopped, nothing was done."
    exit 2
fi

if [ -z "$MODELO" ]; then
    echo "ERROR: QUEUE_MODEL is not set. Pass the model on the command line:"
    echo "  QUEUE_MODEL=<provider>:<model> bash scripts/queue-run-once.sh"
    echo "  examples: nvidia:deepseek-ai/deepseek-v4-flash-0731  |  deepseek:deepseek-chat"
    echo "  forbidden: any ollama-cloud route, and gemini (quota exhausted, 429)."
    exit 2
fi

# --- preflight: everything that can refuse in a second refuses here -------------------------------
#
# Four refusals, and each one closes a failure that was measured, not imagined. On 2026-11-18 this
# queue ran three times and closed nothing:
#
#   1 the tree was dirty when the runner started, so the diff afterwards mixed the worker's work
#     with someone else's -- the runner's whole proof is "the diff is the worker's";
#   2 another worker was in the same tree, and the worker's own log says so;
#   3 the spec's Files block named `src/spi.rs`, which cannot exist because `spi` is a directory  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
#     module: the worker spent its fifty iterations measuring the contradiction;
#   4 1413 s went by before the model was found not to answer.
#
# A dispatch is the most expensive action in this project. Every one of these costs under a second,
# and the last one costs one short turn instead of fifty minutes.
preflight_estatico() {
    local refused=0 dirty pid
    dirty=$(git status --porcelain -- . ':(exclude)_tmp/' ":(exclude)$LOG_REL" 2>/dev/null | head -5)
    if [ -n "$dirty" ]; then
        echo "REFUSED: the tree is not clean -- the runner cannot tell the worker's work from someone else's:"
        printf '%s\n' "$dirty" | sed 's/^/    /'
        refused=1
    fi
    if [ -f "$LOCK" ]; then
        pid=$(cat "$LOCK" 2>/dev/null || true)
        if [ -n "$pid" ] && [ "$pid" != "$$" ] && kill -0 "$pid" 2>/dev/null; then
            echo "REFUSED: another runner is in this tree (pid $pid, lock ${LOCK#$REPO/})."
            refused=1
        fi
    fi
    if [ -f "$REPO/scripts/check-spec-files.py" ] && \
       ! python3 "$REPO/scripts/check-spec-files.py" "$REPO/$SPEC" "$REPO" > "$REPO/_tmp/queue/spec-check.log" 2>&1; then
        echo "REFUSED: the spec's Files block contradicts the tree:"
        sed 's/^/    /' "$REPO/_tmp/queue/spec-check.log"
        refused=1
    fi
    [ "$refused" -eq 0 ]
}

preflight_pong() {
    local saida
    saida=$(timeout 150 "$WORKER_BIN" -p --model "$MODELO" "Answer with the single word PONG" 2>&1 | tr -d '\r')
    case "$saida" in
        *PONG*) echo "preflight: the model answers ($MODELO)"; return 0 ;;
    esac
    echo "REFUSED: the model did not answer PONG -- 150 s, no dispatch, nothing spent."
    printf '%s\n' "$saida" | tail -3 | sed 's/^/    /'
    return 1
}

if [ "${1:-}" = "--dry-run" ]; then
    if ! preflight_estatico; then
        echo "the item would not be dispatched, and the preflight above says why"
        exit 2
    fi
    echo "preflight: the tree is clean, no runner is in it, the spec fits the tree"
    echo "(PONG is not probed in a dry run: it spends a turn)"
    echo "item    : $ID"
    echo "spec    : $SPEC"
    echo "model   : ${MODELO:-(the pi default)}"
    echo "objective: $OBJECTIVO"
    exit 0
fi

echo "== $ID =="
note ""
note "## $(now) -- $ID"
note "$OBJECTIVO"

# --- the lock, then the preflight that runs before a cent is spent --------------------------------
liberar_lock() {
    [ -f "$LOCK" ] && [ "$(cat "$LOCK" 2>/dev/null)" = "$$" ] && rm -f "$LOCK"
    return 0
}
trap liberar_lock EXIT INT TERM
echo "$$" > "$LOCK"

if ! preflight_estatico || ! preflight_pong; then
    note "- preflight: **REFUSED** -- no dispatch, nothing spent, the item stays in the queue."
    echo "the item stays in the queue"
    exit 2
fi

# --- dispatch ----------------------------------------------------------------------------
brief="$REPO/_tmp/queue/$ID-brief.txt"
{
    echo "Implement this spec in this repository. Work only on the files its Files block names."
    echo "Do not commit, do not publish, do not flash. Leave the work in the tree."
    echo "When you are done, write a paragraph on what you did and what is left to do."
    echo
    cat "$REPO/$SPEC"
} > "$brief"

# The session is resumed, never recreated: the work's context (what has already been read, what has been
# decided, the errors already paid for) lives in it, and a new item cannot start from zero.
# `--session <file>` continues the session whose .jsonl this is; it is the same file across items.
SESSAO="$REPO/_tmp/queue/pi-session.jsonl"
pi_args=(-p --yolo --session "$SESSAO")
[ -n "$MODELO" ] && pi_args+=(--model "$MODELO")
[ -n "${QUEUE_PROVIDER:-}" ] && pi_args+=(--provider "$QUEUE_PROVIDER")

inicio=$(date +%s)
timeout 3000 "$WORKER_BIN" "${pi_args[@]}" "$(cat "$brief")" > "$WORKER_LOG" 2>&1
rc_worker=$?
ultima_linha=$(tail -3 "$WORKER_LOG" | tr "\n" " " | cut -c1-160)
segundos=$(( $(date +%s) - inicio ))
note "- worker: rc=$rc_worker, ${segundos}s, log \`_tmp/queue/worker.log\`"

# --- the gate is the only opinion that counts -------------------------------------------
bash "$REPO/scripts/gate.sh" > "$GATE_LOG" 2>&1
rc_gate=$?
verdict=$(grep -E '^VERDICT' "$GATE_LOG" | tail -1)

if [ $rc_gate -ne 0 ]; then
    note "- gate: ${verdict:-no verdict} (rc=$rc_gate) -- **nothing was committed**, the item stays in the queue"
    note "- first failures:"
    grep -E '^  FAIL' "$GATE_LOG" | head -3 | sed 's/^/    - /' >> "$LOG"

    reds=0
    [ -f "$STATE" ] && reds=$(python3 -c "import json;print(json.load(open('$STATE')).get('reds',0))" 2>/dev/null || echo 0)
    reds=$((reds + 1))
    python3 - "$STATE" "$reds" <<'PY'
import json, sys
open(sys.argv[1], "w").write(json.dumps({"reds": int(sys.argv[2])}))
PY
    if [ "$reds" -ge "$MAX_VERMELHOS" ]; then
        note "- **BLOCKED**: $reds reds in a row. The queue stops here and does not retry by itself."
        echo "BLOCKED: $reds reds in a row"
        exit 5
    fi
    report "$ID" "${verdict:-no verdict}" "" red
    exit 1
fi

# --- green: it only counts as done if there was work, and only after the commit ------------------
#
# Two things changed here, each one closing a defect measured on 2026-11-18:
#
#   a) a green gate over an UNCHANGED tree was accepted as work done -- two items
#      were marked "done" with no work at all and no commit. A gate saying "nothing changed" is the
#      opposite of a proof of work: it is the absence of the thing that was to be proven.
#   b) the item was marked BEFORE the commit. If the commit failed, the queue already said "done".
#
# Now: first it asks whether there was work; then it marks, commits, and if the commit
# fails the mark is restored from a copy. The queue never counts an item that is not in the history.
#
# Untracked files count as work: a worker that only creates new files does not touch
# `git diff`, and treating it as "did nothing" would lose its work. But what the lane ITSELF
# writes is nobody's work: the brief, the worker log, the gate log, the state -- and
# `QUEUE-RUN-LOG.md`, which is written by `note` BEFORE it gets here. Measured in the harness: without
# these exclusions, a stub that only does `exit 0` marked the item and committed, because the lane log
# had changed and that was read as the worker's work.
no_change=0
git diff --quiet -- . ":(exclude)$LOG_REL" || no_change=1
git diff --cached --quiet -- . ":(exclude)$LOG_REL" || no_change=1
others=$(git ls-files --others --exclude-standard | grep -v -e '^_tmp/' -e "^$LOG_REL$" || true)
if [ -n "$others" ]; then no_change=1; fi

if [ "$no_change" -eq 0 ]; then
    note "- gate: ${verdict:-PASS} -- **the tree did not change** (not even untracked files): the worker produced no work; item NOT marked, it stays in the queue"
    report "$ID" "${verdict:-PASS}" "" no-work
    exit 4
fi

cp "$QUEUE" "$REPO/_tmp/queue/QUEUE.md.backup"
python3 - "$QUEUE" "$line_number" <<'PY'
import sys, pathlib
f, n = pathlib.Path(sys.argv[1]), int(sys.argv[2])
lines = f.read_text().splitlines()
lines[n-1] = lines[n-1].replace("- [ ] ", "- [x] ", 1)
f.write_text("\n".join(lines) + "\n")
PY

# The commit hook refuses a tree the marker did not certify. The gate ran just now,
# but the marker is from the previous commit: it is redone here, over what is going to be committed.
HOOK="$HOME/.config/git/hooks/gate-pass.sh"
if [ -x "$HOOK" ]; then
    bash "$HOOK" >/dev/null 2>&1 || {
        cp "$REPO/_tmp/queue/QUEUE.md.backup" "$QUEUE"
        echo "ERROR: gate-pass refused the tree; mark restored"
        exit 2
    }
fi

git add -A
if git -c user.name="Marcelo Correa" -c user.email="mvcorrea@gmail.com" \
    commit -q -m "$ID: $OBJECTIVO"; then
    # The guard above asks whether there was work BEFORE the commit, and a file lost in the tree
    # (a log, a draft, this harness's own log) answers yes. The invariant that matters is
    # another one and is checked afterwards: the commit has to contain something beyond the queue and the lane log.
    # Without this, an item can be marked and committed with zero work, which is exactly the
    # defect that this block exists to close.
    work=$(git show --name-only --format='' HEAD \
        | grep -vE "^(docs/05-operations/QUEUE\.md|${LOG_REL}|_tmp/)" | grep -v '^$' || true)
    if [ -z "$work" ]; then
        git reset -q --soft HEAD~1
        cp "$REPO/_tmp/queue/QUEUE.md.backup" "$QUEUE"
        note "- the commit carried no work at all (only the queue and the lane log): commit undone, item stays in the queue"
        report "$ID" "${verdict:-PASS}" "" no-work
        exit 4
    fi
    sha=$(git rev-parse --short HEAD)
    note "- gate: ${verdict:-PASS} — commit \`$sha\`"
else
    cp "$REPO/_tmp/queue/QUEUE.md.backup" "$QUEUE"
    note "- commit **failed** -- mark restored, the item stays in the queue; the work stays in the tree"
    report "$ID" "${verdict:-PASS}" "" commit-failed
    exit 2
fi

python3 - "$STATE" <<'PY'
import json, sys
open(sys.argv[1], "w").write(json.dumps({"reds": 0}))
PY

report "$ID" "${verdict:-PASS}" "$(git rev-parse --short HEAD)" done
restantes=$(grep -c '^- \[ \] ' "$QUEUE" || true)
if [ "$restantes" -eq 0 ]; then
    echo
    echo "QUEUE EMPTY -- nothing more to do."
    echo "ITEMS CLOSED"
    grep '^- \[x\] ' "$QUEUE" | sed 's/^- \[x\] /          /'
    echo "BACKLOG (needs a spec before it can enter the queue)"
    grep '^- \[~\] ' "$QUEUE" | sed 's/^- \[~\] /          /'
fi
exit 0
