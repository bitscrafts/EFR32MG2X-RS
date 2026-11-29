#!/usr/bin/env bash
# The gate that can run without the board.
#
# Every check here has a reason to exist, and each one has failed for real at least once
# in this workspace:
#
#   fmt        the tree drifts into unformatted code that later hides a real diff
#   clippy     zero warnings is the standing rule; 16 accumulated in one afternoon
#   examples   a crate whose examples do not build is a crate nobody can try
#   tests      the classifier's thresholds are only as good as the tests that pin them
#
# What it deliberately does not do:
#
#   - it does not touch hardware. Flashing belongs to scripts/flash.sh, which refuses
#     an image that would overwrite the bootloader.
#   - it does not build the Bluetooth sys crate. That crate has 17 errors from its own
#     bindgen output (`E0609 no field ... &__BindgenUnionField`) and the headers it needs
#     are gitignored, so it cannot be built from a clean checkout by anyone. It is named
#     here rather than silently skipped: a gate that hides a broken crate is worse than no
#     gate.
#
# Usage: scripts/gate.sh
set -uo pipefail
cd "$(dirname "$0")/.."

TARGET=thumbv8m.main-none-eabihf
HOST=x86_64-unknown-linux-gnu

# ## cargo on the PATH, whoever called this
#
# The pre-commit hook runs this script from whatever environment git had, and git does not inherit an
# interactive shell's PATH. Measured 2026-11-21: a commit attempt through the hook reported six unrelated
# failures -- `scripts/gate.sh: line 225: cargo: command not found` among them -- on a tree that had passed the
# same gate minutes earlier from a shell that had exported PATH. A gate whose verdict depends on who called it
# is not a gate; it is a coin. The earlier steps that already prefixed `PATH=... python3` fixed this one call at
# a time instead of at the top.
export PATH="/usr/local/cargo/bin:${PATH}"
if ! command -v cargo >/dev/null 2>&1; then
  echo "VERDICT: FAIL"
  echo "  FAIL  cargo is not on the PATH, so nothing here can be checked"
  exit 1
fi
FAILED=0
# `fail` is called from inside `printf | while` pipelines in three places below, and a pipeline runs in
# a subshell: `FAILED=1` set there is thrown away with the subshell and the verdict then reads PASS on a
# check whose FAIL line is printed right above it. The marker file outlives the subshell, and the verdict
# asks it too. Measured 2026-11-27 on the first run of the `missing_docs` step, which printed a blank
# PASS line while the verdict stayed green. The marker gets a byte, not just a touch: `mktemp` already
# created the file, so its existence says nothing and only its size can.
FAILMARK="$(mktemp)"
trap 'rm -f "$FAILMARK"' EXIT
pass() { printf '  PASS  %s\n' "$1"; }
fail() { printf '  FAIL  %s\n' "$1"; FAILED=1; printf x > "$FAILMARK"; }

echo "=== format ==="
if cargo fmt --all --check >/dev/null 2>&1; then
  pass "cargo fmt --all --check"
else
  fail "cargo fmt --all --check (run: cargo fmt --all)"
fi

# `msg[at..at + N].copy_from_slice(b"...")` with N that does not match the literal compiles and panics on the board.
# It happened three times in one night (`" len="` six into five, `"gatt: no attrs s"` fifteen into sixteen, `"c p="`
# five into four), and every instance was found by flashing a firmware and reading a mailbox that never changed.
# It costs milliseconds here, which is the whole argument for putting it in the gate rather than in a note.
echo "=== message buffers ==="
# The crate documentation's example page is generated. If it does not match the tree it is naming examples that no
# longer exist -- which is a documentation defect that compiles and looks fine on the page.
# Every README, always: a dead link or a path that is not there is the documentation equivalent of a test
# that passes while the code is broken.
if python3 scripts/check-readmes.py --check >/tmp/gate-readmes-all.log 2>&1; then
    printf '  PASS  docs: every README points at something that exists\n'
else
    printf '  FAIL  docs: a README points at something that is not there\n'
    sed -n '1,20p' /tmp/gate-readmes-all.log | sed 's/^/        /'
    FAILED=1
fi

# The module pages are the whole point of the generated docs, and svd2rust writes none of them. A regeneration
# that drops them must fail here, not on docs.rs where nobody would notice until somebody looked.
# "No Description" is what the vendor SVD says 6 859 times; docs.rs showed it on every register. A
# regeneration that brings it back fails here.
if python3 scripts/placeholder-register-docs.py --check >/tmp/gate-pac-regs.log 2>&1; then
    printf '  PASS  pac: no register says "No Description"\n'
else
    printf '  FAIL  pac: registers carry a vendor No Description again\n'
    sed -n '1,6p' /tmp/gate-pac-regs.log | sed 's/^/        /'
    FAILED=1
fi

if python3 scripts/add-pac-module-docs.py --check >/tmp/gate-pac-docs.log 2>&1; then
    printf '  PASS  pac: every module says what it is\n'
else
    printf '  FAIL  pac: module descriptions missing or stale\n'
    sed -n '1,10p' /tmp/gate-pac-docs.log | sed 's/^/        /'
    FAILED=1
fi

# libraries/: a crate here that reaches the hardware stack cannot be tested on the host,
# and that is the whole reason the folder exists. It reads the cargo metadata graph, not a
# grep of cargo tree output: the shell version stayed green while checking nothing, and its
# control proved neither direction. Control: add [dependencies.efr32mg2x-pac] to a library
# in a clone and run this script -- it must print VERDICT: FAIL.
if python3 scripts/check-library-purity.py >/tmp/purity.out 2>&1; then
    printf '  PASS  libraries: all of them stay testable on the host\n'
else
    printf '  FAIL  libraries: one of them reaches the hardware stack\n'
    sed 's/^/        /' /tmp/purity.out | head -5
    FAILED=1
fi

# The example the README tells the reader to copy has to compile, the way a stranger would read it. Every other check
# reads the crate; this one reads the pair (Cargo.toml, program) the reader receives, and it was the only one that
# caught the missing panic-halt.
if python3 scripts/check-readme-example.py crates/efr32mg2x-pac/README.md /tmp/gate-readme-example --target thumbv8m.main-none-eabihf >/tmp/gate-readme-example.log 2>&1; then
    printf '  PASS  docs: the README example builds in an empty crate\n'
else
    printf '  FAIL  docs: the README example does not build\n'
    sed -n '1,6p' /tmp/gate-readme-example.log | sed 's/^/        /'
    FAILED=1
fi

if python3 scripts/gen-pac-examples-doc.py --check >/tmp/gate-examples-doc.log 2>&1; then
  pass "crate docs: the example list matches the tree"
else
  fail "crate docs: $(tail -1 /tmp/gate-examples-doc.log)"
fi

# The HAL README states how many public modules and examples the crate has, and those numbers are typed by hand. They
# drifted twice on 2026-11-25 -- one module added, the count left at the old value -- which is the same failure as a rubric
# row that describes code that no longer exists: a number a reader trusts and nobody checked. Compared against the tree.
stated_mods=$(grep -oE '[0-9]+ public modules' crates/efr32mg2x-hal/README.md | head -1 | grep -oE '[0-9]+')
stated_examples=$(grep -oE 'public modules \(`pub mod` in `src/lib.rs`\) and [0-9]+ examples' crates/efr32mg2x-hal/README.md | head -1 | grep -oE '[0-9]+ examples' | grep -oE '[0-9]+')
real_mods=$(grep -c '^pub mod' crates/efr32mg2x-hal/src/lib.rs)
real_examples=$(ls crates/efr32mg2x-hal/examples/*.rs 2>/dev/null | wc -l)
echo "=== memory layout ==="
if python3 scripts/check-one-layout.py >/tmp/gate-layout.log 2>&1; then
  tail -1 /tmp/gate-layout.log
else
  cat /tmp/gate-layout.log | sed 's/^/  /'
  fail "memory layout: one provider and its reservation"
fi

if [ "$stated_mods" = "$real_mods" ] && [ "$stated_examples" = "$real_examples" ]; then
  pass "hal README counts: $real_mods modules, $real_examples examples"
else
  fail "hal README says ${stated_mods:-?} modules and ${stated_examples:-?} examples; the tree has $real_mods and $real_examples"
fi

# Prose in this repository is English. The conversation with the operator is Portuguese and the deliverables sent to
# him are Portuguese, but nothing that lands in the tree is: a stranger reading docs.rs or GitHub cannot be asked to
# read Portuguese. A quotation inside guillemets is exempt, because translating a quotation makes it a paraphrase.
# The tree is not there yet -- 59 markers sit on the published surface and ~1000 in session records -- so the check runs
# against a budget that may only fall: translations lower it in the same commit, and nothing silently raises it.
if bash scripts/check-language.sh >/tmp/gate-language.log 2>&1; then
    pass "$(sed -n 's/^ *PASS *language: //p' /tmp/gate-language.log | head -1)"
else
    fail "$(sed -n 's/^ *FAIL *language: //p' /tmp/gate-language.log | head -1)"
    sed -n '3,8p' /tmp/gate-language.log | sed 's/^/        /'
fi

if python3 scripts/check-root-readme.py >/tmp/gate-root-readme.log 2>&1; then
  pass "root README counts: $(tail -1 /tmp/gate-root-readme.log | sed 's/^PASS //')"
else
  fail "root README counts: $(grep -m1 '^FAIL' /tmp/gate-root-readme.log | sed 's/^FAIL //')"
fi

# Every crate that ships gets its README generated from scripts/templates/readme-<name>.tmpl, and the gate refuses a README
# that has drifted from it. The list of "crates that ship" comes from check-publishable.py, so adding a crate to the
# published set immediately requires a template for it -- the rule cannot be forgotten, only enforced.
if python3 scripts/gen-crate-readme.py --all --check >/tmp/gate-readmes.log 2>&1; then
  pass "docs: every README is generated from its template"
else
  fail "docs: $(grep -m1 '^FAIL' /tmp/gate-readmes.log | sed 's/^FAIL //')"
fi

# A generated file whose generator is lost can only be edited by hand, in the way its own header forbids. This one was
# generated by a script living in /projects/_tmp, one cleanup away from gone (`B18`). The check regenerates and
# compares, so the table cannot drift from the script that produces it.
if PATH="/usr/local/cargo/bin:$PATH" python3 scripts/emit-ble-config.py --check >/tmp/gate-ble-config.log 2>&1; then
  pass "radio: the BLE config table matches its generator"
else
  fail "radio: $(grep -m1 '^FAIL' /tmp/gate-ble-config.log | sed 's/^FAIL //')"
fi

# Every `unsafe` block in the HAL has to say what it is relying on. The check exists because the sweep below happened
# twice already (2026-11-17 and 2026-11-25) and the notes decay as soon as a new register write arrives unexamined.
if python3 scripts/check-safety-notes.py >/tmp/gate-safety.log 2>&1; then
  pass "unsafe: $(tail -1 /tmp/gate-safety.log | sed 's/VERDICT: PASS //')"
else
  fail "unsafe: $(grep -m1 '  ' /tmp/gate-safety.log)"
fi

# What would be published, read the way a stranger reads it. cargo publish --dry-run compiles the package and never
# looks at it: that is how ef32mg2x-hal 0.1.0 reached crates.io announcing "I2C/SPI/Timers next" with all three in the
# tree, and linking a docs/PHASE2_PLAN.md that does not exist.
if PATH="/usr/local/cargo/bin:$PATH" python3 scripts/check-publishable.py >/tmp/gate-publishable.log 2>&1; then
  pass "crates.io: the package says what the tree does"
else
  fail "crates.io: $(grep -m1 '^  ' /tmp/gate-publishable.log)"
fi

# Every example of every crate, built with the features it needs. This script existed since 2026-11-15 and was called by
# nothing, which is how two crates shipped binaries that could not link (`_critical_section_1_0_acquire` missing in
# both `-sys` crates) while the gate stayed green: a check that nothing runs is a comment with a shebang.
if bash scripts/check-examples-build.sh >/tmp/gate-examples.log 2>&1; then
  pass "examples: $(grep -m1 '^VERDICT' /tmp/gate-examples.log | sed 's/^VERDICT: PASS //')"
else
  fail "examples: $(grep -m1 'FAIL' /tmp/gate-examples.log | sed 's/^ *//')"
fi

# A handle that owns a peripheral block must not be duplicable. `Board::converter` hands the converter out once, and a
# `Copy` on that handle walked straight past the claim table -- two owners of one IADC, last writer wins, nothing saying
# so. Checked by shape (a public struct holding a block, with Copy or Clone) rather than by name, so the next one of
# these is caught without anyone remembering this paragraph.
if bash scripts/check-handles-are-unique.sh crates/efr32mg2x-hal/src >/tmp/gate-handles.log 2>&1; then
  pass "claims: no handle that owns a block can be duplicated"
else
  fail "claims: $(grep -m1 '^FAIL' /tmp/gate-handles.log | sed 's/^FAIL //')"
fi

# Every crate must point at the layer below it: hal -> pac, bsp -> hal and pac. A crate that never
# names what it is built on reads as though it were standalone, and a reader landing there cannot walk
# the stack. The rule lives here, not in a habit, because this is the kind of thing that erodes.
if python3 scripts/check-crate-refs.py >/tmp/gate-crate-refs.log 2>&1; then
  pass "docs: every crate points at the layer below it"
else
  fail "docs: $(grep -m1 '^FAIL' /tmp/gate-crate-refs.log | sed 's/^FAIL //')"
fi

# Every linker script that can produce an image must start at or above 0x08006000, and a dangerous one must never ship
# inside a published crate. This is the brick check, at the source rather than at the flash command.
if PATH="/usr/local/cargo/bin:$PATH" python3 scripts/check-flash-addresses.py >/tmp/gate-flash-addr.log 2>&1; then
  pass "flash: no image can be written into the bootloader"
else
  fail "flash: $(grep -m1 '^  ' /tmp/gate-flash-addr.log | sed 's/^  //')"
fi

# Nothing the workspace loads may reach outside the checkout. One line in a member manifest cost every CI job of a
# whole morning (2026-11-27): a path dependency pointing at a directory that only exists on the development machine,
# which cargo resolves when the workspace loads. The local gate was green precisely because that directory was there.
if python3 scripts/check-workspace-paths.py . >/tmp/gate-paths.log 2>&1; then
  pass "$(sed -n 's/^  PASS  //p' /tmp/gate-paths.log | head -1)"
else
  grep -E '^  FAIL|^        ' /tmp/gate-paths.log | while IFS= read -r line; do fail "${line#  FAIL  }"; done
fi

# One README per public module, and each one still describing the module. The rule is in CLAUDE.md since the beginning
# and nothing checked it: 35 public modules carried zero per-module READMEs while the gate was green, because the only
# generator in the tree writes one README per CRATE. The checker fails on a missing README, on a surviving
# `TODO(measured)` marker, on a public item with no API row, and on inspecting zero modules.
# The checker is the Hermes skill's file, installed here byte-identically because a CI runner has no `~/.hermes`.
# One authority, one installed copy: where the skill is present, drift between the two is a failure; where it is not
# (every runner), the comparison prints a named SKIP instead of pretending it passed.
SKILL_COPY="$HOME/.hermes/skills/software-development/hal-module-readme/scripts/check-module-readmes.py"
if [ -f "$SKILL_COPY" ]; then
  if cmp -s "$SKILL_COPY" scripts/check-module-readmes.py; then
    pass "skill artefact: scripts/check-module-readmes.py matches the skill's copy"
  else
    fail "skill artefact: scripts/check-module-readmes.py has drifted from $SKILL_COPY (copy the skill's file, do not edit this one)"
  fi
else
  echo "  SKIP  skill artefact: the hal-module-readme skill is not on this machine, so drift cannot be compared here"
fi

if python3 scripts/check-module-readmes.py --hal crates/efr32mg2x-hal >/tmp/gate-module-readmes.log 2>&1; then
  pass "$(sed -n 's/^  PASS  //p' /tmp/gate-module-readmes.log | head -1)"
else
  grep -E '^  FAIL|^        ' /tmp/gate-module-readmes.log | head -8 | while IFS= read -r line; do fail "${line#  FAIL  }"; done
fi

# The chip has to be usable without the board. `hal_no_board` is the example that proves it, and a guard so nobody
# quietly makes it depend on the board again -- the whole point of the file is that it has no board in it.
if grep -qE 'Board::|board::Board|use .*hal::board' crates/efr32mg2x-hal/examples/hal_no_board.rs 2>/dev/null; then
    fail "lib:       hal_no_board depends on the board crate, which is the thing it exists to prove is not needed"
else
    pass "chip without board: hal_no_board builds a driver from pac::Peripherals alone"
fi

if bash scripts/check-no-mangle-names.sh --self-test >/tmp/gate-no-mangle.log 2>&1 \
   && bash scripts/check-no-mangle-names.sh >>/tmp/gate-no-mangle.log 2>&1; then
    pass "no-mangle: every symbol the HAL exports carries the HAL_ prefix"
else
    fail "lib:       a #[no_mangle] item in the HAL has a bare name (a product may own it)" /tmp/gate-no-mangle.log
fi

# `missing_docs` as a mechanism, not a slogan: every crate denies the lint, the only `allow` in the tree
# sits on a module that includes bindgen output, and a fixture with an undocumented item is compiled to
# prove the lint still fires. The measurement behind it is 0 undocumented items across 33 crates
# (`--measure`, 2026-11-27); the six crates that carried 74 hand-written undocumented items before this
# existed are named in `docs/04-reference/MISSING-DOCS-2026-11-27.md`.
if python3 scripts/check-missing-docs.py >/tmp/gate-missing-docs.log 2>&1; then
  line=$(sed -n 's/^  PASS  //p' /tmp/gate-missing-docs.log | tail -1)
  # A PASS line this gate cannot read is a passing check nobody can see; the first run of this step
  # produced exactly that (`  PASS  ` with nothing after it) because the script was printing at
  # column 0. Refuse it rather than report an empty pass.
  if [ -n "$line" ]; then pass "$line"; else fail "missing_docs: the check passed and printed no PASS line"; fi
else
  # `grep ... | while` calls nothing when the grep matches nothing, and the gate would then report
  # PASS on a check that just failed. Said out loud instead.
  detail=$(grep -E '^  FAIL|^        ' /tmp/gate-missing-docs.log | head -12)
  if [ -n "$detail" ]; then
    printf '%s\n' "$detail" | while IFS= read -r line; do fail "${line#  FAIL  }"; done
  else
    fail "missing_docs: the check failed and printed nothing this gate can read"
  fi
fi

# The product itself, which now lives in `apps/dosimeter-ble` -- outside the workspace, because it depends on
# `dosimeter-mg24` and that crate is outside the repository by its own project's rule. A path dependency pointing outside
# the checkout is resolved when the workspace loads, so keeping the firmware as a workspace member made every CI job
# fail with `failed to read /projects/dosimeter-mg24/Cargo.toml` (measured 2026-11-27). Quarantined there, the repository
# builds anywhere and the firmware builds where the model lives.
#
# The skip is named, never silent: on a machine without the model there is nothing to build, and saying so is the honest
# result. A skip that hid a broken product build would be worse than no check -- so where the model *is* present, a
# failure is a failure.
if [ ! -f /projects/dosimeter-mg24/Cargo.toml ]; then
  echo "  SKIP  product: /projects/dosimeter-mg24 is not on this machine, so the firmware cannot be built here"
elif PATH="/usr/local/cargo/bin:$PATH" cargo build --release --manifest-path apps/dosimeter-ble/Cargo.toml \
    --target "$TARGET" >/tmp/gate-dosimeter.log 2>&1; then
  pass "product: the dosimeter firmware builds with the features it ships with"
else
  fail "product: $(grep -m1 '^error' /tmp/gate-dosimeter.log | sed 's/^error[^:]*: *//')"
fi

# The Embassy time driver, same story: `required-features` means the loop above builds no such target, and this is
# the example that proves `schedule_wake` reaches a waker through the comparator.
if PATH="/usr/local/cargo/bin:$PATH" cargo build --release -p efr32mg2x-xiao-bsp --target "$TARGET" \
    --features "sense" --example embassy_driver_systrc >/tmp/gate-embassy.log 2>&1; then
  pass "embassy: the time driver's example builds (waker through the comparator)"
else
  fail "embassy: $(grep -m1 '^error' /tmp/gate-embassy.log | sed 's/^error[^:]*: *//')"
fi

# The other half of the same seam: the executor and `Timer` on the same driver. Two examples because the two can
# fail differently -- a driver without a consumer calls a waker nobody waits on, a consumer without a driver sits
# with its tasks unrun.
if PATH="/usr/local/cargo/bin:$PATH" cargo build --release -p efr32mg2x-xiao-bsp --target "$TARGET" \
    --features "sense" --example embassy_task_systrc >/tmp/gate-embassy-task.log 2>&1; then
  pass "embassy: the executor's example builds (a Timer waking a task)"
else
  fail "embassy task: $(grep -m1 '^error' /tmp/gate-embassy-task.log | sed 's/^error[^:]*: *//')"
fi

# The night queue must refuse to mark an item "done" when no work came out of the worker. The rule lives in
# `queue-run-once.sh`; this exercises the script itself, in a throwaway repository, with a worker that is not pi
# -- including the case where the only thing that changed was the queue file the worker edited.
if bash scripts/test-queue-run-once.sh >/tmp/gate-queue.log 2>&1; then
  pass "queue lane: four ways of not doing the work, all refused ($(grep -c '^  PASS' /tmp/gate-queue.log) cases)"
else
  fail "queue lane: $(grep -m1 '^  FAIL' /tmp/gate-queue.log | sed 's/^  FAIL *//')"
fi

if python3 scripts/check-copy-len.py crates/ >/tmp/gate-copy-len.log 2>&1; then
  pass "copy_from_slice lengths ($(tail -1 /tmp/gate-copy-len.log))"
else
  fail "copy_from_slice length mismatch"
  sed -n '1,8p' /tmp/gate-copy-len.log | sed 's/^/        /'
fi

# Every crate in the workspace gets checked, discovered rather than listed: a hardcoded list
# silently stops covering the crate that was added last, which is the one that needs it most.
CRATES=$(ls -d crates/*/ libraries/*/ 2>/dev/null | sed 's:/*$::')
# Named here so the gap is visible instead of silent:
#   efr32mg24-bluetooth-sys, efr32mg24-rail-sys  bindgen output does not compile from a clean
#                                                checkout; their headers are gitignored
#   efr32mg24-bootloader, bootloader-test-app     separate workspaces, excluded from this
#                                                one on purpose
SKIP="efr32mg24-bluetooth-sys efr32mg24-rail-sys efr32mg24-bootloader bootloader-test-app"
pkg_name() {
  # The crates.io name lives in the manifest; the directory keeps its old name. Read it, never infer it. A directory
  # with no manifest is not a crate: return nothing instead of sending sed after a file that is not there.
  [ -f "$1/Cargo.toml" ] || return 1
  sed -n 's/^name *= *"\([^"]*\)"/\1/p' "$1/Cargo.toml" | head -1
}

features_for() {
  # Keyed by directory basename on purpose: the crates.io name may change, the directory may not.
  case "$1" in
    efr32mg2x-pac|efr32mg2x-hal) echo "--features rt" ;;
    xiao-mg24-bsp) echo "--features sense" ;;  # the microphone and the IMU exist only on the Sense variant
    # `efr32mg24-radio` and `xiao-expansion-base-bsp` need no baseline: every one of their examples declares its own
    # `required-features`, and the gate now builds each example with exactly those (scripts/example-groups.py).
    # Adding a baseline here for them is what made the two untagged radio examples stop linking.
    *) echo "" ;;
  esac
}

echo "=== clippy, zero warnings ==="
for dir in $CRATES; do
  pkg=$(pkg_name "$dir")
  # The skip list is keyed by directory: a rename must not resurrect a crate that is deliberately not gated.
  case " $SKIP " in *" $(basename "$dir") "*) continue ;; esac
  [ -f "$dir/Cargo.toml" ] || continue
  extra=$(features_for "$(basename "$dir")")
  out=$(cargo clippy --release --target "$TARGET" -p "$pkg" $extra 2>&1)
  # `cargo:warning=` from a build script is echoed as "warning: <crate>@<version>: ..." and is an
  # INFORMATIVE message, not a lint. Counting those made this check fail crates whose own code had
  # zero warnings — a gate that lies in the strict direction is still a gate that lies.
  n=$(printf '%s\n' "$out" | grep -E '^warning: [a-z]' | grep -vE '^warning: [a-z0-9_-]+@[0-9.]+:' | wc -l)
  if printf '%s\n' "$out" | grep -qE '^error'; then
    fail "$pkg clippy (does not compile)"
  elif [ "$n" -eq 0 ]; then
    pass "$pkg clippy, 0 warnings"
  else
    fail "$pkg clippy, $n warnings"
  fi
done

# The skip list above leaves efr32mg24-rail-sys out of every other step. That crate gets its own
# check, so being excluded from the gate does not mean being unmeasured.
echo "=== rail-sys (skipped above, checked here) ==="
if bash scripts/check-rail-sys.sh; then
  pass "rail-sys: builds, clippy clean, 802.15.4 bindings present"
else
  fail "rail-sys: $(grep -m1 'FAIL' /tmp/check-rail-sys.log 2>/dev/null || echo 'see scripts/check-rail-sys.sh')"
fi

echo "=== examples build ==="
for dir in $CRATES; do
  pkg=$(pkg_name "$dir")
  # The skip list is keyed by directory: a rename must not resurrect a crate that is deliberately not gated.
  case " $SKIP " in *" $(basename "$dir") "*) continue ;; esac
  [ -f "$dir/Cargo.toml" ] || continue
  # The crate-level baseline its examples need but do not declare (the HAL's examples all need `rt`), composed with the
  # features each group declares in Cargo.toml.
  baseline=$(features_for "$(basename "$dir")" | sed 's/^--features //')
  count=$(ls "$dir/examples/"*.rs 2>/dev/null | wc -l)
  # A domain crate's examples run on the host: they are how its API is exercised without a
  # board, and building them for the embedded target would be the wrong question.
  case "$dir" in
    libraries/*) example_target="$HOST" ;;
    *)          example_target="$TARGET" ;;
  esac
  # What cargo built, not what the directory holds, and each example with the features *it* declares.
  #
  # Two defects lived here, and the second only showed once the first was fixed:
  #   * the count came from `ls examples/*.rs`, while an example behind `required-features` is *skipped*, not failed --
  #     `efr32mg2x-radio` printed "7 examples" while building 2;
  #   * one union of features per crate is the wrong instrument: with the union enabled, radio's two untagged examples
  #     stop *linking* (`rust-lld` exit 1), so the union build can neither prove the five nor leave the two alone.
  # Groups are computed from Cargo.toml, so the number of cargo invocations is the number of distinct feature vectors.
  built=0
  if ! groups=$(python3 scripts/example-groups.py "$dir" 2>/dev/null); then
    fail "$pkg: could not read the example groups from its Cargo.toml"
    continue
  fi
  while IFS=$'\t' read -r group_features group_names; do
    [ -z "${group_features:-}" ] && continue
    example_args=()
    for one in ${group_names}; do example_args+=(--example "$one"); done
    combined="${baseline}"
    [ "${group_features}" != "-" ] && combined="${combined:+${combined},}${group_features}"
    feature_args=()
    [ -n "${combined}" ] && feature_args=(--features "${combined}")
    if cargo build --release --target "$example_target" -p "$pkg" "${feature_args[@]}" "${example_args[@]}" \
         --message-format=json-render-diagnostics >/tmp/gate-examples-$pkg.json 2>/tmp/gate-examples-$pkg.log; then
      built=$((built + $(python3 scripts/count-built-examples.py "/tmp/gate-examples-$pkg.json" 2>/dev/null || echo 0)))
    else
      fail "$pkg: examples do not build (features: ${group_features}, examples: ${group_names})"
      echo "--- first errors from /tmp/gate-examples-$pkg.log:"
      if grep -qE "^error(\[|:)" "/tmp/gate-examples-$pkg.log"; then
        grep -E "^error(\[|:)" -A4 "/tmp/gate-examples-$pkg.log" | head -20 | sed 's/^/      /'
      else
        tail -20 "/tmp/gate-examples-$pkg.log" | sed 's/^/      /'
      fi
      built=-1
      break
    fi
  done <<< "${groups}"
  if [ "${built}" -ge 0 ]; then
    if [ "${built}" -lt "${count}" ]; then
      fail "$pkg: $count examples on disk, $built built -- the rest are skipped, so nothing compiles them"
    else
      pass "$pkg: $built examples"
    fi
  fi
  # A hardware crate whose API nothing builds is a crate whose API is not tested. Only the
  # crates that own pins are held to this; the PAC is exercised by its own 19 examples and
  # the domain crates by their host tests.
  case "$pkg" in
    *-bsp)
      if [ "$count" -eq 0 ]; then
        fail "$pkg: exposes hardware but has no examples"
      fi
      ;;
  esac
done
# An example that lives in a directory is only built by `--examples` if its [[example]]
# block declares it. A directory nobody declared compiles never and fails silently, so the
# check is on the declaration, from the name the manifest gives it.
for dir in crates/*/examples/*/; do
  [ -f "${dir}main.rs" ] || continue
  crate=$(basename "$(dirname "$(dirname "$dir")")")
  rel="examples/$(basename "$dir")/main.rs"
  name=$(grep -B4 "path = \"$rel\"" "crates/$crate/Cargo.toml" | grep -m1 '^name = ' | cut -d'"' -f2)
  if [ -n "$name" ]; then
    pass "$crate: $rel declared as example \"$name\""
  else
    fail "$crate: $rel is not declared in Cargo.toml (it would never build)"
  fi
done

echo "=== layer boundaries: the PAC belongs to the PAC, the wiring to a BSP ==="
# These are the four rules the stack exists to keep. Each one has been broken at least once,
# and every time it was broken the code still compiled — which is why they are checks here and
# not paragraphs in a document.

# 1. An example may only name the layer it demonstrates. A HAL example that mentions the PAC
#    is a HAL that failed to hand out what it owns; the caller then has to steal the singleton.
# Comments are stripped before the search: the rule is about code that *names* a PAC type, and a documentation line
# that mentions `pac::X::steal()` is explaining why the example does not use it. Matching those made the honest
# examples the ones that failed, which is how a rule gets reworded away instead of kept.
offenders=$(grep -rn "efr32mg24_pac\|pac::" crates/*/examples/ --include=*.rs 2>/dev/null \
  | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' \
  | grep -vE "^crates/(efr32mg2x-pac|efr32mg24-bluetooth-sys|efr32mg24-rail-sys)/" \
  | cut -d: -f1 | sort -u || true)
if [ -z "$offenders" ]; then
  pass "examples outside the PAC crate name no PAC type"
else
  fail "examples outside the PAC crate name a PAC type: $(echo "$offenders" | tr '\n' ' ')"
fi

# 2. A BSP must not re-export the PAC. An application holding it can reconfigure what the board
#    claimed to own, and every layer above becomes advisory.
offenders=$(grep -rln "pub use efr32mg24_pac" crates/*/src/ 2>/dev/null | grep -v "^crates/efr32mg2x-hal/" || true)
if [ -z "$offenders" ]; then
  pass "no BSP re-exports the PAC"
else
  fail "a BSP re-exports the PAC: $(echo "$offenders" | tr '\n' ' ')"
fi

# 3. The HAL must not put a register block in a public signature. The moment it does, every
#    caller needs a PAC handle to use a driver.
if grep -rqE "pub (fn|const fn) [^\n]*pac::[a-z0-9_]*::RegisterBlock" crates/efr32mg2x-hal/src/ 2>/dev/null; then
  fail "the HAL exposes a register block in a public signature"
else
  pass "the HAL exposes no register block publicly"
fi

# 4. Every crate in the hardware stack carries at least one example, and a crate with hardware
#    in it carries examples for each level it exposes. A crate with zero examples passes every
#    other check trivially and its API rots in silence.
for dir in crates/*/ libraries/*/; do
  [ -f "${dir}Cargo.toml" ] || continue
  name=$(basename "$dir")
  case "$name" in
    cmsis-stubs|efr32mg24-bootloader|bootloader-test-app) continue ;;
  esac
  # one example is a file, or a directory with a main.rs; a project's modules are not examples
  n=$(find "$dir/examples" -maxdepth 1 -name '*.rs' 2>/dev/null | wc -l)
  for d in "$dir"examples/*/; do [ -f "${d}main.rs" ] && n=$((n + 1)); done
  if [ "$n" -gt 0 ]; then
    pass "$name: $n examples of its own level"
  else
    fail "$name: no examples -- its API is not built by anything"
  fi
done


# 5. An example may not steal a core peripheral. SysTick and the cycle counter belong to the HAL
#    (`board.delay()`, `hal::dwt`), for the same reason the PAC does: an example that steals one
#    has no owner for it, and two owners of SysTick is a delay that lies.
offenders=$(grep -rln "Peripherals::steal" crates/*/examples/ --include=*.rs 2>/dev/null \
  | grep -v "^crates/efr32mg2x-pac/" \
  | grep -v "^crates/efr32mg24-bluetooth-sys/" \
  | grep -v "^crates/efr32mg24-rail-sys/" || true)
if [ -z "$offenders" ]; then
  pass "no example steals a core peripheral"
else
  fail "an example steals a core peripheral: $(echo "$offenders" | tr '\n' ' ')"
fi


# 6. A BSP example names only its own crate. Reaching for `efr32mg2x_hal::` inside a BSP
#    example makes it an example of the layer below, living in the wrong crate -- the same
#    defect as a HAL example that names the PAC. The BSP re-exports the HAL, so the path
#    `xiao_mg24_bsp::hal::...` is available and keeps the name in the right crate.
offenders=$(grep -rln "efr32mg2x_hal::\|efr32mg24_pac::" crates/*-bsp/examples/ 2>/dev/null || true)
if [ -z "$offenders" ]; then
  pass "BSP examples name only their own crate"
else
  fail "a BSP example names the layer below: $(echo "$offenders" | tr '\n' ' ')"
fi

# 7. A crate that declares the PAC must use it.
#
# Measured 2026-11-25: both BSP crates listed `efr32mg2x-pac` as a dependency and neither contained a single `pac::`. They
# were going through the HAL correctly -- and the unused dependency was a door left open, because the next person who
# cannot find a HAL method has the PAC one `use` away and no signal that they crossed a layer. A dependency nobody uses
# is not neutral: it is the shortest path to the wrong one.
#
# Crates that legitimately sit below the HAL are exempt by name, not by pattern.
pac_unused=""
for dir in crates/*/; do
  [ -f "${dir}Cargo.toml" ] || continue
  name=$(basename "$dir")
  grep -q 'efr32mg2x-pac' "${dir}Cargo.toml" || continue
  case "$name" in
    efr32mg2x-pac|efr32mg24-bootloader|bootloader-test-app|embassy-efr32|cmsis-stubs) continue ;;
  esac
  uses=$(grep -rc 'pac::' "$dir/src" 2>/dev/null | awk -F: '{s+=$2} END {print s+0}')
  [ "${uses:-0}" -eq 0 ] && pac_unused="$pac_unused $name"
done
if [ -z "$pac_unused" ]; then
  pass "every crate that declares the PAC uses it"
else
  fail "declares the PAC and never uses it:$pac_unused"
fi

echo "=== a DMA destination must be static (compile check) ==="
# The soundness of `Transfer`/`Pending` lives in a signature: `&mut [T]` plus `Drop` reads as safe until
# `core::mem::forget` removes the `Drop`. No runtime test can see that; the compiler can, and this refuses unless the
# stack-buffer form is rejected *for the right reason*.
if bash scripts/check-dma-soundness.sh --self-test >/tmp/gate-dma-self.log 2>&1 \
   && bash scripts/check-dma-soundness.sh >/tmp/gate-dma.log 2>&1; then
  pass "dma: $(tail -1 /tmp/gate-dma.log | sed 's/^PASS  //')"
else
  fail "dma: the compile check did not pass"
  # The half that fails may be the self-test, and its output goes to its own log: printing only gate-dma.log is how this
  # step reported "see /tmp/gate-dma.log" with no diagnosis at all when the self-test was the half that died.
  for f in /tmp/gate-dma-self.log /tmp/gate-dma.log; do
    [ -s "$f" ] && { echo "      --- $(basename "$f")"; sed 's/^/      /' "$f" | tail -8; }
  done
fi

echo "=== the README's first example, compiled ==="
# The crate README is the crate's front page: it is what docs.rs shows first, and it is generated from a template, so
# it can rot like any snippet. It had: six imports of which five were unused, a `let mut board` that never mutated,
# and a dependency block missing `critical-section-single-core` -- so following it produced
# `undefined symbol: _critical_section_1_0_acquire`, not a blinking LED (measured 2026-11-28). The HAL is `no_std`
# plus Cortex-M assembly, so it has no doctests at all and `cargo test --doc` cannot be the instrument; this script
# builds the snippet for the real target with `deny(warnings)`, and its `--self-test` requires a broken snippet to
# be refused.
if bash scripts/check-readme-snippet.sh --self-test >/tmp/gate-snippet-self.log 2>&1 \
   && bash scripts/check-readme-snippet.sh >/tmp/gate-snippet.log 2>&1; then
  pass "readme: $(tail -1 /tmp/gate-snippet.log | sed 's/^PASS  //')"
else
  fail "readme: the snippet did not compile"
  for f in /tmp/gate-snippet-self.log /tmp/gate-snippet.log; do
    [ -s "$f" ] && { echo "      --- $(basename "$f")"; sed 's/^/      /' "$f" | tail -10; }
  done
fi

echo "=== the moved cores: one copy each ==="
# A core that was moved into the HAL must leave a shim, not a second copy, or the host tests prove a file the
# firmware does not run. The check is here because it was written in July and never called: a green gate used to
# say nothing about it, and the timer's period planner was the duplicate it would have caught (found 2026-11-28).
# `--self-test` runs first: a check whose own verdict is untested is a check that can pass while broken.
if python3 scripts/check-core-split.py --self-test >/tmp/gate-core-split-self.log 2>&1 \
   && python3 scripts/check-core-split.py >/tmp/gate-core-split.log 2>&1; then
  pass "core split: $(tail -1 /tmp/gate-core-split.log | cut -c5-)"
else
  fail "core split: $(grep -m1 -E 'FAIL|Error' /tmp/gate-core-split.log 2>/dev/null || echo 'see /tmp/gate-core-split.log')"
  grep -E 'FAIL' /tmp/gate-core-split.log 2>/dev/null | head -5 | sed 's/^/      /'
fi

echo "=== host tests: domain crates ==="
# Every crate under libraries/ must build and test on the host, and must not drag in
# anything from the hardware stack. That second half is the rule that keeps them testable:
# one dependency on a HAL turns `cargo test` into a cross-compilation.
for dir in libraries/*/; do
  [ -f "${dir}Cargo.toml" ] || continue
  name=$(basename "$dir")
  pkg=$(pkg_name "$dir")

  if cargo test -p "$pkg" --target "$HOST" >"/tmp/gate-$name.log" 2>&1; then
    n=$(grep -oE '[0-9]+ passed' "/tmp/gate-$name.log" | head -1)
    pass "$name: host tests (${n:-passed})"
  else
    fail "$name: host tests"
  fi

  # Doc-tests, because a code block in a doc comment is documentation a reader will copy, and until 2026-11-25 nothing
  # compiled one. `cargo test` does not run them; only `--doc` does. A crate with no doc-tests reports "0 passed", which
  # is honest: the check exists so that a doc-test that stops compiling is a red gate rather than a broken page.
  if cargo test -p "$pkg" --doc --target "$HOST" >"/tmp/gate-$name-doc.log" 2>&1; then
    n=$(grep -oE '[0-9]+ passed' "/tmp/gate-$name-doc.log" | head -1)
    pass "$name: doc-tests (${n:-0 passed})"
  else
    fail "$name: doc-tests"
  fi

  # The hardware stack, as a dependency, in any kind: normal or build.
  #
  # Until 2026-11-22 this check could not run and printed "pass" anyway -- three faults, each hiding the next:
  # `-p "$name"` asked cargo for the *directory* name (`adc-core`) instead of the package name
  # (`efr32mg2x-adc-core`); `-e no-dev` cannot be combined with `--edges normal,build`, so cargo exited 101 and
  # printed no tree at all; and stderr went to /dev/null, so grep found nothing and the `else` branch took the pass.
  # It is the guard of the premise that these crates test on the host, and it has never guarded anything.
  #
  # A check that cannot run is a FAIL, never a pass: the pass is what certifies the defect it exists to catch.
  #
  # Near-misses that must still take the normal path, and were shown to against real `cargo tree` output: a library
  # depending on another library of the same family (`efr32mg2x-adc-core` -> `efr32mg2x-sysrtc-core`), and the root
  # line itself, whose name starts `efr32mg2x-` -- which is why line 1 is skipped.
  if ! arvore="$(cargo tree -p "$pkg" -e normal,build --prefix none 2>&1)"; then
    fail "$name: cargo tree failed, so this check could not run"
  elif printf '%s\n' "$arvore" | tail -n +2 \
      | grep -qE '^(efr32mg2x-(pac|hal)|efr32mg24-|motion-detection|cortex-m|xiao-)'; then
    fail "$name: depends on the hardware stack"
  else
    pass "$name: no hardware dependency"
  fi
done

# The HAL's own pure-logic modules. This was missing until 2026-11-27 and it was not cosmetic: the crate carries 102
# `#[test]`s (route.rs 10, alias.rs 1, rtc/pcf8563.rs 2, and the cores/) and the loop above walks `libraries/*/` only,
# so no gate ran a single one of them. A review found it; running the command by hand showed
# `102 passed; 0 failed; 0.00 s`, which is the point -- the tests were not dead, the gate was blind to them.
#
# `--lib`, not the bare `cargo test`, because `--doc` cannot work for this crate: its doc comments carry inline asm
# (`isb 0xf`, sysrtc.rs:331) that the host assembler rejects, and a doc-test needs a test harness, which `thumbv8m`
# does not have. That is a separate debt recorded in the module READMEs, not something this step can close.
if [ -f crates/efr32mg2x-hal/Cargo.toml ]; then
  if cargo test -p efr32mg2x-hal --lib --target "${HOST}" >/tmp/gate-hal-host.log 2>&1; then
    n=$(grep -oE '[0-9]+ passed' /tmp/gate-hal-host.log | head -1)
    pass "efr32mg2x-hal: host tests (${n:-passed})"
  else
    fail "efr32mg2x-hal: host tests"
    grep -E '^(error|test .* FAILED)' /tmp/gate-hal-host.log | head -5
  fi
fi

# The documentation, built the way docs.rs builds it, with warnings denied.
#
# Until 2026-11-29 no gate step built the docs at all, and the crate's landing page on docs.rs is a product page: it is
# what `cargo add` shows, and what a stranger reads before the source. `#![deny(missing_docs)]` was in place and passing,
# which is why the debt was invisible -- that attribute proves an item HAS a doc comment, never that the comment points
# at something. Measured when this step was added: eight warnings, four of them links to items that had been renamed or
# made private, and a module list naming two modules that no longer exist (`gpio`, now `pin`, and a `prelude` that never
# existed) while missing nineteen that do. `-D warnings` is what turns the next one red instead of publishing it.
#
# `--cfg docsrs` and the target are the ones `[package.metadata.docs.rs]` declares, so this is the same page docs.rs
# renders, not a host build that happens to pass. `--no-deps`: a dependency's warnings are not this crate's to fix.
if [ -f crates/efr32mg2x-hal/Cargo.toml ]; then
  if RUSTDOCFLAGS="-D warnings --cfg docsrs" \
     cargo doc --no-deps -p efr32mg2x-hal --target "$TARGET" >/tmp/gate-hal-doc.log 2>&1; then
    pass "efr32mg2x-hal: rustdoc builds clean, warnings denied (docs.rs target and cfg)"
  else
    fail "efr32mg2x-hal: rustdoc, warnings denied"
    grep -E '^(error|warning)' /tmp/gate-hal-doc.log | head -5
  fi
fi

# Every other crate in the workspace, documented with warnings denied.
#
# The docs.rs pages of the `*-sys` crates carry the vendor headers' own text, generated by `build.rs` into `out/bindings.rs`
# at build time (measured 2026-11-29: 749 warnings for rail-sys, 783 for bluetooth-sys). Those are not this repository's
# prose, they are regenerated on every build, and hand-editing them would be falsifying the vendor's documentation. The
# PAC is the same shape of debt but a different cause: its module docs are SVD register descriptions, generated and then
# committed, so the brackets in `[3:0]` are read as intra-doc links (measured: 96 in `devinfo/moduleinfo.rs`, 21 per
# `*_s/if_.rs`). Those three are exempt from `-D warnings` and their warning count is printed instead, so that the number
# is visible and cannot grow quietly. Everything else is held to zero.
# Which crates the workspace actually holds. Two directories under `crates/` carry a manifest that cargo refuses to parse
# (`[lib] name = ...` with no `src/lib.rs`) and are excluded from the workspace, so `-p <their name>` matches nothing and
# the step would report a failing build that was never attempted. They are named here, not silently skipped.
DOC_MEMBERS=$(cargo metadata --no-deps --format-version 1 2>/dev/null | python3 -c \
  'import json,sys; print(" ".join(p["name"] for p in json.load(sys.stdin)["packages"]))')
for dir in crates/*/; do
  [ -f "${dir}Cargo.toml" ] || continue
  name=$(basename "$dir")
  pkg=$(pkg_name "$dir")
  case " $DOC_MEMBERS " in
    *" $pkg "*) ;;
    *) echo "  note  $name: not a workspace member (its manifest does not parse); nothing to document"; continue ;;
  esac
  case "$pkg" in
    efr32mg2x-hal) continue ;;   # already done above, with its docs.rs target and cfg
    efr32mg2x-pac|efr32mg2x-rail-sys|efr32mg2x-bluetooth-sys)
      if cargo doc --no-deps -p "$pkg" --target "$TARGET" >"/tmp/gate-$name-doc.log" 2>&1; then
        n=$(grep -cE '^warning' "/tmp/gate-$name-doc.log" || true)
        pass "$name: rustdoc (exempt from -D warnings: ${n:-0} warning(s) inside generated vendor/SVD text)"
      else
        fail "$name: rustdoc could not build at all"
        grep -E '^error' "/tmp/gate-$name-doc.log" | head -3
      fi
      continue
      ;;
  esac
  if RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p "$pkg" --target "$TARGET" >"/tmp/gate-$name-doc.log" 2>&1; then
    pass "$name: rustdoc builds clean, warnings denied"
  else
    fail "$name: rustdoc, warnings denied"
    grep -E '^(error|warning)' "/tmp/gate-$name-doc.log" | head -3
  fi
done

# The other direction, which rustdoc cannot check: a module that exists and is absent from the front page's list. It
# renders no warning, because there is no broken link -- just a reader who never learns the module is there.
# Every workspace crate has a README. Twenty-one of thirty-three did not on 2026-11-29 and the gate said
# `OK 77 README files` throughout, because it checked the READMEs that exist and never asked whether a crate had one.
if [ -f scripts/gen-library-readme.py ]; then
  if python3 scripts/gen-library-readme.py --check >/tmp/gate-crate-readme.log 2>&1; then
    pass "$(tail -1 /tmp/gate-crate-readme.log | sed 's/^PASS  //')"
  else
    fail "crates without a README"
    grep -E '^  ' /tmp/gate-crate-readme.log | head -6
  fi
fi

# Every module README has the same shape: one `#` title, and the six sections in order, spelled the same. The standard
# was read out of 30 of the 31 READMEs; what was missing was the form, not the content -- fourteen files used `#` for
# their section headings, so the same page rendered as six top-level titles in one module and six second-level in the next.
# A path is the address of the code a text discusses. A move that changes fourteen module paths breaks every address
# written by hand -- 99 of them across 27 files survived the move on 2026-11-29, because only READMEs were checked.
if [ -f scripts/check-dead-paths.py ]; then
  if python3 scripts/check-dead-paths.py --self-test >/tmp/gate-dead-paths.log 2>&1 && python3 scripts/check-dead-paths.py >>/tmp/gate-dead-paths.log 2>&1; then
    pass "$(tail -1 /tmp/gate-dead-paths.log | sed 's/^PASS  //')"
  else
    fail "a path in the tree points at a file that is not there"
    grep -E '^  FAIL|^FAIL' /tmp/gate-dead-paths.log | head -6
  fi
fi

# The HAL carries HAL examples; a board program belongs to the BSP. The debt is a list that may only shrink.
if [ -f scripts/check-hal-layering.sh ]; then
  if bash scripts/check-hal-layering.sh --self-test >/tmp/gate-layering.log 2>&1 && bash scripts/check-hal-layering.sh >>/tmp/gate-layering.log 2>&1; then
    pass "$(tail -1 /tmp/gate-layering.log | sed 's/^PASS  //')"
  else
    fail "HAL layering: board code outside the allowlist, or a stale entry in it"
    grep -E '^  FAIL|^FAIL' /tmp/gate-layering.log | head -6
  fi
fi

# The checklist a reader must follow before changing anything names its own files and commands; this refuses a checklist
# that points at a file which moved or a command that no longer answers.
if [ -f scripts/check-module-shape.py ]; then
  if python3 scripts/check-module-shape.py --self-test >/tmp/gate-shape.log 2>&1 && python3 scripts/check-module-shape.py >>/tmp/gate-shape.log 2>&1; then
    pass "$(tail -1 /tmp/gate-shape.log | sed 's/^PASS  //')"
  else
    fail "module shape: a file does not follow its template, or the allowlist is stale"
    grep FAIL /tmp/gate-shape.log | head -5
  fi
fi

# A queue item names the files it will touch. A spec whose Files block contradicts the tree cost the queue fifty tool
# iterations on 2026-11-18 and closed nothing; this refuses that shape before a dispatch spends anything.
if [ -f scripts/check-spec-files.py ]; then
  if python3 scripts/check-spec-files.py --self-test >/tmp/gate-specfiles.log 2>&1; then
    pass "$(tail -1 /tmp/gate-specfiles.log | sed 's/^  PASS  //')"
  else
    fail "check-spec-files: the self-test did not pass, so the rule it encodes is unproven"
    grep -E 'FAIL' /tmp/gate-specfiles.log | head -3
  fi
fi

if [ -f scripts/check-preflight.py ]; then
  if python3 scripts/check-preflight.py --self-test >/tmp/gate-preflight.log 2>&1 && python3 scripts/check-preflight.py >>/tmp/gate-preflight.log 2>&1; then
    pass "$(tail -1 /tmp/gate-preflight.log | sed 's/^PASS  //')"
  else
    fail "the pre-flight checklist names something that is gone or does not answer"
    tail -3 /tmp/gate-preflight.log
  fi
fi

if [ -f scripts/check-module-readme.py ]; then
  if python3 scripts/check-module-readme.py --self-test >/tmp/gate-module-readme.log 2>&1; then
    if python3 scripts/check-module-readme.py >>/tmp/gate-module-readme.log 2>&1; then
      pass "$(tail -1 /tmp/gate-module-readme.log | sed 's/^PASS  //')"
    else
      fail "module READMEs that deviate from the template"
      grep -E '^  FAIL' /tmp/gate-module-readme.log | head -6
    fi
  else
    fail "check-module-readme self-test"
    tail -3 /tmp/gate-module-readme.log
  fi
fi

if [ -f scripts/check-crate-doc-modules.py ]; then
  if python3 scripts/check-crate-doc-modules.py >/tmp/gate-doc-modules.log 2>&1; then
    pass "$(tail -1 /tmp/gate-doc-modules.log | sed 's/^  PASS  //')"
  else
    fail "crate doc: the front page's module list disagrees with `pub mod`"
    grep -E 'exists, not in the list|in the list, does not exist' /tmp/gate-doc-modules.log | head -6
  fi
fi

echo
echo "not gated on purpose:"
echo "  cmsis-stubs              -- a build-support crate: C only, no Rust API, no examples"
echo
# The marker is the verdict's memory of a `fail` raised inside a subshell.
if [ -s "$FAILMARK" ]; then FAILED=1; fi
if [ "$FAILED" -eq 0 ]; then
  echo "VERDICT: PASS"
else
  echo "VERDICT: FAIL"
fi
exit "$FAILED"