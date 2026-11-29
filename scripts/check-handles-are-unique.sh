#!/usr/bin/env bash
# Refuse a handle that owns a peripheral block and can be duplicated.
#
# Why this exists: `microphone::Converter` derived `Clone, Copy` until 2026-11-28. `Board::converter` hands the
# converter out once, through the claim table -- and a copy of the returned handle walked straight past it, so two
# owners of one IADC's configuration could exist and the last writer won with nothing saying so. The claim table was
# decorative for the one type nobody re-read.
#
# A rule in a document gets broken; this is the check. It looks for the shape rather than the name: a public struct
# whose body holds a PAC block, a `Peripheral`, or a `&'static ...RegisterBlock`, with `Copy` or `Clone` in its derive.
#
# Exit codes: 0 clean, 1 finding, 2 misuse.
set -uo pipefail

root="${1:-crates/efr32mg2x-hal/src}"
[ -d "$root" ] || { echo "not a directory: $root" >&2; exit 2; }

python3 - "$root" <<'PY'
import pathlib, re, sys

root = pathlib.Path(sys.argv[1])
findings = []

# Explicit suppressions, each with the reason that sustains it. An entry that stops matching a real finding
# makes the script fail: an allowlist that rots silently is the same disease it was meant to cure.
ALLOW = {
    ("clock/clocks.rs", "Clocks"):
        "read-only: it carries the measured frequencies, has no method that writes a register, so a copy "
        "duplicates a snapshot and not a claim",
}
used = set()
for f in sorted(root.rglob("*.rs")):
    source = f.read_text()
    # a public struct, with the derive immediately above it (if any) and the body
    for m in re.finditer(r'(?ms)^(?P<preceding>(?:^#\[[^\n]*\]\n|^///[^\n]*\n)*)pub struct (?P<name>\w+)\s*\{(?P<body>[^}]*)\}', source):
        body = m.group("body")
        if not re.search(r'pac::|Peripheral|RegisterBlock', body):
            continue
        derive = re.search(r'#\[derive\(([^)]*)\)\]', m.group("preceding"))
        if derive and re.search(r'\b(Copy|Clone)\b', derive.group(1)):
            key = (str(f.relative_to(root)), m.group("name"))
            if key in ALLOW:
                used.add(key)
                continue
            line = source[: m.start()].count("\n") + 1
            findings.append((str(f), line, m.group("name"), derive.group(1).strip()))

for f, line, name, der in findings:
    print(f"FAIL  {f}:{line}: `{name}` owns a block and derives `{der}` -- a copy of a claimed handle escapes the claim table")
stale = sorted(set(ALLOW) - used)
for f, name in stale:
    print(f"FAIL  allowlist entry `{f}:{name}` no longer matches a finding -- remove it or explain it again")
if stale:
    sys.exit(1)

if findings:
    print(f"VERDICT: FAIL {len(findings)} handle(s) can be duplicated")
    sys.exit(1)
print(f"VERDICT: PASS no handle that owns a block can be duplicated ({root})")
PY
