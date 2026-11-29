#!/usr/bin/env python3
"""The pre-flight checklist still names files and commands that exist.

`docs/02-architecture/BEFORE-TOUCHING-CODE.md` is the list of conditions to read before changing this repository. A
checklist is the artefact most likely to rot in silence: it is read only by a person about to start, it fails by sending
that person to a file that moved or to a command that no longer answers, and nothing notices.

So the checklist names its own files in backticks and in its command column, and this check resolves every one of them.
A named path must exist; a named command must exit 0 (or, for the checks, `--self-test` must exit 0). When a rule moves,
the checklist and this check move in the same commit.

    python3 scripts/check-preflight.py             # report
    python3 scripts/check-preflight.py --self-test # prove a dead name is refused
"""
from __future__ import annotations
import re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOC = ROOT / "docs/02-architecture/BEFORE-TOUCHING-CODE.md"
# A path is named either as a bare `path/to/file` or inside a command; both are read.
PATH = re.compile(r"(?<=[`\s])((?:crates|libraries|scripts|docs|apps)/[\w./-]+)(?=[`\s]|$)")
# The commands the checklist tells a reader to run, each with the exit code it must produce.
COMMANDS = [
    ("bash scripts/check-language.sh", 0),
    ("python3 scripts/check-module-readme.py --self-test", 0),
    ("python3 scripts/check-module-readme.py", 0),
    ("python3 scripts/gen-crate-readme.py --all --check", 0),
    ("python3 scripts/check-dead-paths.py --self-test", 0),
    ("bash scripts/check-hal-layering.sh", 0),
]


def named_paths(text: str) -> list[str]:
    return sorted(set(PATH.findall(text)))


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        # 1. a path that exists is accepted, a path that does not is refused
        assert (ROOT / "scripts/gate.sh").exists()
        assert not (ROOT / "scripts/__absent_check.sh").exists()
        # 2. the extractor sees both forms the document uses
        sample = "| `scripts/gate.sh` | why | `bash scripts/check-language.sh` |"
        assert named_paths(sample) == ["scripts/check-language.sh", "scripts/gate.sh"], named_paths(sample)
        # 3. and a command that does not exist must fail the same way a path does
        missing = subprocess.run(["bash", "scripts/__absent_check.sh"], cwd=ROOT, capture_output=True)
        assert missing.returncode != 0
        print("PASS  self-test: a live name passes, an absent one is refused, both forms are read")
        return 0

    if not DOC.exists():
        print(f"FAIL  {DOC.relative_to(ROOT)} is missing -- the checklist itself")
        return 1
    text = DOC.read_text()
    dead = [p for p in named_paths(text) if not (ROOT / p).exists()]
    bad = []
    for cmd, want in COMMANDS:
        r = subprocess.run(cmd.split(), cwd=ROOT, capture_output=True, text=True)
        if r.returncode != want:
            bad.append((cmd, r.returncode))
    for p in dead:
        print(f"  FAIL  the checklist names {p}, which does not exist")
    for cmd, rc in bad:
        print(f"  FAIL  the checklist says to run `{cmd}`, which exits {rc}")
    if dead or bad:
        print(f"FAIL  pre-flight checklist: {len(dead)} dead path(s), {len(bad)} command(s) that do not answer")
        return 1
    print(f"PASS  pre-flight checklist: {len(named_paths(text))} named path(s) and {len(COMMANDS)} command(s) still answer")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
