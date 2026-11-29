#!/usr/bin/env python3
"""Refuse a spec whose Files block contradicts the tree.

## Why this exists

On 2026-11-18 the queue dispatched a worker against a spec that named `src/spi.rs`. That file cannot  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
exist: `spi` is a directory module, so the path is `src/spi/mod.rs`. The worker spent its whole turn
budget -- fifty tool iterations -- measuring the contradiction, and returned rc=1 having written
nothing. The spec was wrong, and nothing between the spec and the dispatch was looking.

The check is narrow on purpose. It does not judge whether a named file is the *right* file; it
refuses one shape only, the shape that cost that night: a `.rs` path whose stem is an existing
directory. Everything else that does not exist yet is reported as `to be created`, because a spec
that writes a new file is normal and refusing it would make the check unusable.

## Usage

    python3 scripts/check-spec-files.py <spec> [repo-root]
    python3 scripts/check-spec-files.py --self-test

Exits: 0 the Files block is consistent with the tree | 1 a contradiction | 2 unusable arguments
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path

CONTRADICTION = "the path cannot exist: its stem is a directory"


def files_block(text):
    """Return the lines of the `## Files` section, or [] when the spec has none."""
    lines = text.splitlines()
    out = []
    inside = False
    for line in lines:
        if re.match(r"^##\s+Files\b", line):
            inside = True
            continue
        if inside and re.match(r"^##\s", line):
            break
        if inside:
            out.append(line)
    return out


def named_paths(text):
    """Every backticked path-like token in the Files section, in order, deduplicated."""
    seen = []
    for line in files_block(text):
        for token in re.findall(r"`([^`]+)`", line):
            token = token.strip()
            if "/" not in token or token.startswith("http"):
                continue
            if token not in seen:
                seen.append(token)
    return seen


def check(spec, root):
    """Return (contradictions, created, existing) for one spec."""
    text = Path(spec).read_text()
    contradictions, created, existing = [], [], []
    for token in named_paths(text):
        path = root / token
        if path.exists():
            existing.append(token)
            continue
        # The defect of 2026-11-18: `src/spi.rs` while `src/spi/` is a directory module.  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
        if token.endswith(".rs"):
            stem = path.with_suffix("")
            if stem.is_dir():
                contradictions.append(token)
                continue
        created.append(token)
    return contradictions, created, existing


def self_test():
    """Three cases, and the middle one is the control that proves the rule is not just 'absent'."""
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "src" / "spi").mkdir(parents=True)
        (root / "src" / "spi" / "mod.rs").write_text("// module\n")

        def spec(name, body):
            p = root / name
            p.write_text("# spec\n\n## Files\n\n" + body + "\n")
            return p

        cases = [
            ("a .rs path whose stem is a directory", spec("a.md", "`src/spi.rs`"), 1),  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
            ("the control: a file inside that directory", spec("b.md", "`src/spi/mod.rs`"), 0),
            ("a path that does not exist yet", spec("c.md", "`src/new_thing.rs`"), 0),  # dead-path-ok: a path that must not exist, quoted as the defect this check refuses
        ]
        for label, path, want in cases:
            got = 1 if check(path, root)[0] else 0
            mark = "PASS" if got == want else "FAIL"
            if got != want:
                failures += 1
            print(f"  {mark}  check-spec-files: {label} -> rc={got} (want {want})")
    return 0 if failures == 0 else 1


def main(argv):
    if len(argv) > 1 and argv[1] == "--self-test":
        return self_test()
    if len(argv) < 2:
        print("usage: check-spec-files.py <spec> [repo-root]", file=sys.stderr)
        return 2
    spec = Path(argv[1])
    root = Path(argv[2]) if len(argv) > 2 else Path(".")
    if not spec.is_file():
        print(f"ERROR: no such spec: {spec}", file=sys.stderr)
        return 2

    contradictions, created, existing = check(spec, root)
    for token in existing:
        print(f"  ok            {token}")
    for token in created:
        print(f"  to be created {token}")
    if contradictions:
        for token in contradictions:
            print(f"  REFUSED       {token} -- {CONTRADICTION}")
        print(f"  FAIL  check-spec-files: {len(contradictions)} contradiction(s) in {spec.name}")
        return 1
    print(f"  PASS  check-spec-files: {len(existing)} existing, {len(created)} to be created")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
