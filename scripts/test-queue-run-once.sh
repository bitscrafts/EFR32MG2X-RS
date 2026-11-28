#!/usr/bin/env bash
# Exercises `queue-run-once.sh` in a disposable repository, with a worker that is not pi.
#
# ## Why this exists
#
# Two items were marked "done" with no work at all on 2026-11-18: the script marked the item before
# committing, and accepted a PASS gate over an unchanged tree as if it were work. A rule
# like that is not fixed by reading -- it is fixed by exercising the script, which is what this file does.
#
# ## The four cases, and what each one catches
#
#   1) a worker that produces nothing    -> item NOT marked, exit 4 (and not 0)
#   2) a worker that produces work   -> item marked AND committed, with the work inside
#   3) a commit that fails           -> mark restored, no commit, exit 2
#   4) a worker that only touches the queue -> the tree changed, but the commit carries no work: undone, exit 4
#
# Case 4 is what proves the second guard. Without it, the guard that compares the commit's
# content would be code nobody ran -- and a guard that never runs is an unproven guard.
#
# The worker is replaced through `QUEUE_PI`, which the script accepts for the same reason it accepts
# `QUEUE_MODEL`: a script that only runs with the real worker cannot be tested.
set -uo pipefail

REPO=$(cd "$(dirname "$0")/.." && pwd) || exit 1
T=$(mktemp -d -t qtest.XXXXXX) || exit 1
L="$T-logs"
mkdir -p "$L"
falhas=0

limpar() {
    # It only deletes what this script created with mktemp, and only if the name is really its own. A guard
    # that runs with the variable empty, or with a path that is not the expected one, deletes the wrong
    # directory -- that has already happened in this workspace. Here the guard fails towards not deleting.
    case "${T:-}" in
        */qtest.*) [ -d "$T" ] && rm -rf "$T" ;;
    esac
    case "${L:-}" in
        */qtest.*) [ -d "$L" ] && rm -rf "$L" ;;
    esac
}
trap limpar EXIT

mkdir -p "$T/scripts" "$T/docs/05-operations"
cp "$REPO/scripts/queue-run-once.sh" "$T/scripts/queue-run-once.sh"

# The test repository's gate always returns PASS: what is measured here is the queue, not the code.
printf '#!/usr/bin/env bash\necho "VERDICT: PASS"\nexit 0\n' > "$T/scripts/gate.sh"
chmod +x "$T/scripts/gate.sh"

printf '# Spec de teste\n\nUm item que existe para exercitar o script.\n' \
    > "$T/docs/05-operations/SPEC-B99.md"

cd "$T" || exit 1
git init -q
git config user.name "Teste"
git config user.email "teste@local"
git config --local core.hooksPath .git/hooks

# The model is mandatory by design; the stub ignores it.
export QUEUE_MODEL="teste:stub"

printf '#!/bin/sh\nexit 0\n' > "$T/noop"
printf '#!/bin/sh\necho "worker output" > WORKER-OUTPUT.txt\nexit 0\n' > "$T/work"
printf '#!/bin/sh\necho "note do worker na propria fila" >> docs/05-operations/QUEUE.md\nexit 0\n' \
    > "$T/na-fila"
chmod +x "$T/noop" "$T/work" "$T/na-fila"

estado_limpo() {
    cat > "$T/docs/05-operations/QUEUE.md" <<'QUEUE'
# QUEUE

- [ ] B99 | docs/05-operations/SPEC-B99.md | item de teste
QUEUE
    rm -f "$T/WORKER-OUTPUT.txt"
    git add -A >/dev/null 2>&1
    git commit -q -m "fila limpa" >/dev/null 2>&1
    base=$(git rev-parse HEAD)
}

marked() { grep -c '^- \[x\] B99' "$T/docs/05-operations/QUEUE.md" 2>/dev/null || true; }
commits() { git rev-list --count "$base"..HEAD 2>/dev/null || echo 0; }

result() {
    if [ "$1" -eq 1 ]; then
        printf '  PASS  queue-run-once: %s\n' "$2"
    else
        printf '  FAIL  queue-run-once: %s\n' "$2"
        falhas=1
    fi
}

# --- case 1: a worker that does nothing ----------------------------------------------------
estado_limpo
QUEUE_PI="$T/noop" bash "$T/scripts/queue-run-once.sh" > "$L/case1.log" 2>&1
rc1=$?; m1=$(marked); c1=$(commits)
if [ "$rc1" -eq 4 ] && [ "$m1" -eq 0 ] && [ "$c1" -eq 0 ]; then
    result 1 "case 1 (worker with no work): rc=4, item not marked, no commit"
else
    result 0 "caso 1: rc=$rc1 (esperado 4), marked=$m1 (0), commits=$c1 (0) -- ver $L/case1.log"
fi

# --- case 2: a worker that produces work -------------------------------------------------
estado_limpo
QUEUE_PI="$T/work" bash "$T/scripts/queue-run-once.sh" > "$L/case2.log" 2>&1
rc2=$?; m2=$(marked); c2=$(commits)
no_commit=$(git show --stat --format='' HEAD 2>/dev/null | grep -c 'WORKER-OUTPUT.txt' || true)
if [ "$rc2" -eq 0 ] && [ "$m2" -eq 1 ] && [ "$c2" -eq 1 ] && [ "$no_commit" -ge 1 ]; then
    result 1 "case 2 (real work): item marked and commit with the worker's file"
else
    result 0 "case 2: rc=$rc2 (0), marked=$m2 (1), commits=$c2 (1), file=$no_commit (>=1) -- see $L/case2.log"
fi

# --- case 3: the commit fails ------------------------------------------------------------
estado_limpo
printf '#!/bin/sh\necho "hook de teste recusa" >&2\nexit 1\n' > "$T/.git/hooks/pre-commit"
chmod +x "$T/.git/hooks/pre-commit"
QUEUE_PI="$T/work" bash "$T/scripts/queue-run-once.sh" > "$L/case3.log" 2>&1
rc3=$?; m3=$(marked); c3=$(commits)
if [ "$rc3" -eq 2 ] && [ "$m3" -eq 0 ] && [ "$c3" -eq 0 ]; then
    result 1 "case 3 (the commit fails): mark restored, no commit"
else
    result 0 "caso 3: rc=$rc3 (esperado 2), marked=$m3 (0), commits=$c3 (0) -- ver $L/case3.log"
fi
rm -f "$T/.git/hooks/pre-commit"

# --- case 4: the worker only touches the queue -------------------------------------------
estado_limpo
QUEUE_PI="$T/na-fila" bash "$T/scripts/queue-run-once.sh" > "$L/case4.log" 2>&1
rc4=$?; m4=$(marked); c4=$(commits)
if [ "$rc4" -eq 4 ] && [ "$m4" -eq 0 ] && [ "$c4" -eq 0 ]; then
    result 1 "case 4 (only the queue changed): commit undone, item not marked"
else
    result 0 "caso 4: rc=$rc4 (esperado 4), marked=$m4 (0), commits=$c4 (0) -- ver $L/case4.log"
fi

exit "$falhas"