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
#   5) a tree that is already dirty -> refused before dispatch, exit 2, someone else's file not committed
#   6) a spec whose Files block names a path that cannot exist -> refused before dispatch, exit 2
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
failures=0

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
cp "$REPO/scripts/check-spec-files.py" "$T/scripts/check-spec-files.py"

# The test repository's gate always returns PASS: what is measured here is the queue, not the code.
printf '#!/usr/bin/env bash\necho "VERDICT: PASS"\nexit 0\n' > "$T/scripts/gate.sh"
chmod +x "$T/scripts/gate.sh"

printf '# Test spec\n\nAn item that exists to exercise the script.\n' \
    > "$T/docs/05-operations/SPEC-B99.md"

cd "$T" || exit 1
git init -q
git config user.name "Test"
git config user.email "test@local"
git config --local core.hooksPath .git/hooks

# The model is mandatory by design; the stub ignores it.
export QUEUE_MODEL="test:stub"

# Every stub answers PONG first: the runner probes the model before it spends a turn on the item, and a
# stub that stays silent is refused -- which is the probe working, not the harness failing.
printf '#!/bin/sh\necho PONG\nexit 0\n' > "$T/noop"
printf '#!/bin/sh\necho PONG\necho "worker output" > WORKER-OUTPUT.txt\nexit 0\n' > "$T/work"
printf '#!/bin/sh\necho PONG\necho "the worker appended this line" >> docs/05-operations/QUEUE.md\nexit 0\n' \
    > "$T/na-fila"
chmod +x "$T/noop" "$T/work" "$T/na-fila"

estado_limpo() {
    cat > "$T/docs/05-operations/QUEUE.md" <<'QUEUE'
# QUEUE

- [ ] B99 | docs/05-operations/SPEC-B99.md | test item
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
        failures=1
    fi
}

# --- case 1: a worker that does nothing ----------------------------------------------------
estado_limpo
QUEUE_PI="$T/noop" bash "$T/scripts/queue-run-once.sh" > "$L/case1.log" 2>&1
rc1=$?; m1=$(marked); c1=$(commits)
if [ "$rc1" -eq 4 ] && [ "$m1" -eq 0 ] && [ "$c1" -eq 0 ]; then
    result 1 "case 1 (worker with no work): rc=4, item not marked, no commit"
else
    result 0 "case 1: rc=$rc1 (want 4), marked=$m1 (0), commits=$c1 (0) -- see $L/case1.log"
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
printf '#!/bin/sh\necho "test hook refuses" >&2\nexit 1\n' > "$T/.git/hooks/pre-commit"
chmod +x "$T/.git/hooks/pre-commit"
QUEUE_PI="$T/work" bash "$T/scripts/queue-run-once.sh" > "$L/case3.log" 2>&1
rc3=$?; m3=$(marked); c3=$(commits)
if [ "$rc3" -eq 2 ] && [ "$m3" -eq 0 ] && [ "$c3" -eq 0 ]; then
    result 1 "case 3 (the commit fails): mark restored, no commit"
else
    result 0 "case 3: rc=$rc3 (want 2), marked=$m3 (0), commits=$c3 (0) -- see $L/case3.log"
fi
rm -f "$T/.git/hooks/pre-commit"

# --- case 4: the worker only touches the queue -------------------------------------------
estado_limpo
QUEUE_PI="$T/na-fila" bash "$T/scripts/queue-run-once.sh" > "$L/case4.log" 2>&1
rc4=$?; m4=$(marked); c4=$(commits)
if [ "$rc4" -eq 4 ] && [ "$m4" -eq 0 ] && [ "$c4" -eq 0 ]; then
    result 1 "case 4 (only the queue changed): commit undone, item not marked"
else
    result 0 "case 4: rc=$rc4 (want 4), marked=$m4 (0), commits=$c4 (0) -- see $L/case4.log"
fi

# --- case 5: the tree is dirty when the runner starts -------------------------------------
#
# The runner's whole proof is "the diff afterwards is the worker's". If the tree was dirty first,
# the diff is partly someone else's and the item is marked on work nobody dispatched.
estado_limpo
echo "work from somebody else" > FOREIGN.txt
QUEUE_PI="$T/work" bash "$T/scripts/queue-run-once.sh" > "$L/case5.log" 2>&1
rc5=$?; m5=$(marked); c5=$(commits)
foreign=$(git show --stat --format='' HEAD 2>/dev/null | grep -c 'FOREIGN.txt' || true)
if [ "$rc5" -eq 2 ] && [ "$m5" -eq 0 ] && [ "$c5" -eq 0 ] && [ "$foreign" -eq 0 ]; then
    result 1 "case 5 (dirty tree): refused rc=2, nothing marked, the foreign file not committed"
else
    result 0 "case 5: rc=$rc5 (want 2), marked=$m5 (0), commits=$c5 (0), foreign=$foreign (0) -- see $L/case5.log"
fi
rm -f FOREIGN.txt

# --- case 6: the spec's Files block contradicts the tree -----------------------------------
#
# `src/spi.rs` cannot exist while `src/spi/` is a directory module. On 2026-11-18 that cost fifty  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
# tool iterations and the item closed nothing.
estado_limpo
mkdir -p "$T/src/spi" && echo "// module" > "$T/src/spi/mod.rs"
printf '# spec\n\n## Files\n\n`src/spi.rs`\n' > "$T/docs/05-operations/SPEC-B99.md"  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
git add -A >/dev/null 2>&1; git commit -q -m "a spec that lies" >/dev/null 2>&1
base=$(git rev-parse HEAD)
QUEUE_PI="$T/work" bash "$T/scripts/queue-run-once.sh" > "$L/case6.log" 2>&1
rc6=$?; m6=$(marked); c6=$(commits)
if [ "$rc6" -eq 2 ] && [ "$m6" -eq 0 ] && [ "$c6" -eq 0 ]; then
    result 1 "case 6 (a spec whose Files block lies): refused rc=2, nothing marked"
else
    result 0 "case 6: rc=$rc6 (want 2), marked=$m6 (0), commits=$c6 (0) -- see $L/case6.log"
fi


exit "$failures"
