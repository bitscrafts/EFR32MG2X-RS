#!/usr/bin/env python3
"""Check every README in this repo against the tree it describes.

Three questions, because each has already cost real time here:

  1. does every relative link resolve?
  2. does every path it names in backticks exist?
  3. does it point at a local machine (/projects, /root, /tmp, _tmp)?

Usage: python3 scripts/check-readmes.py [--check]
Exit 1 (only with --check) when anything is wrong.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP = ("target/", ".git/", "vendor/", "blobs/", ".claude/")
LINK = re.compile(r"\]\(([^)#\s]+)")
TICK = re.compile(r"`([A-Za-z0-9_./-]+\.[A-Za-z0-9]+)`")
LOCAL = re.compile(r"(/projects/|/root/|/tmp/|_tmp/)")

problems = 0

# A name cited in prose is not a path: `pac_led_blink` in a README means examples/pac_led_blink.rs, and
# reporting that as missing is the false positive that makes a checker useless. A name is accepted when a
# file of that basename exists anywhere in the repo; only a name that exists nowhere is a real drift.
BASENAMES = {f.name for f in ROOT.rglob("*") if f.is_file()}
EXTENSOES = (".rs", ".md", ".toml", ".sh", ".py", ".json", ".svg", ".c", ".h", ".ld", ".csv", ".bin", ".yml")


def readmes():
    for p in sorted(ROOT.rglob("README.md")):
        rel = p.relative_to(ROOT).as_posix()
        if not any(s in rel + "/" for s in SKIP):
            yield p, rel


for path, rel in readmes():
    text = path.read_text(errors="replace")
    for m in LINK.finditer(text):
        alvo = m.group(1).strip()
        if alvo.startswith(("http://", "https://", "mailto:", "#")):
            continue
        if not (path.parent / alvo).exists() and not (ROOT / alvo).exists():
            print(f"{rel}: link does not resolve: {alvo}")
            problems += 1
    for m in TICK.finditer(text):
        ref = m.group(1)
        if not ("/" in ref or "." in ref):
            continue
        # `0.7.7` is a version and `-Tlink.x` is a linker flag, not files
        if re.fullmatch(r"\d+(\.\d+)+", ref) or ref.startswith("-"):
            continue
        if not ("/" in ref or ref.endswith(EXTENSOES)):
            continue
        # `OUT_DIR/bindings.rs` is where Cargo puts a generated file at build time -- not a path in the repo
        if ref.split("/")[0] in ("OUT_DIR", "$OUT_DIR", "${OUT_DIR}"):
            continue
        if (ROOT / ref).exists() or (path.parent / ref).exists():
            continue
        # a path that names a file of the crate it sits in, written from the crate root
        crate = path.parent
        if (crate / ref).exists():
            continue
        if ref.rsplit("/", 1)[-1] in BASENAMES:
            continue
        # a doc may name a file to say it is gone -- that is the opposite of drift
        inicio = text.rfind("\n", 0, m.start())
        fim = text.find("\n", m.end())
        line_no = text[inicio + 1: fim if fim > 0 else len(text)].lower()
        if any(k in line_no for k in ("removed", "deleted", "no longer", "superseded", "gone")):
            continue
        print(f"{rel}: names a path that does not exist: {ref}")
        problems += 1
    # A {{placeholder}} the generator did not substitute is a broken README that passes every other check:
    # check-publishable compares README with the template and the two stay identical.
    for m in re.finditer(r"\{\{[a-z_]+\}\}", text):
        line_no = text[: m.start()].count("\n") + 1
        print(f"{rel}:{line_no}: unsubstituted placeholder {m.group(0)}")
        problems += 1
    for m in LOCAL.finditer(text):
        line_no = text[: m.start()].count("\n") + 1
        print(f"{rel}:{line_no}: points at a local machine: {m.group(1)}")
        problems += 1

total = sum(1 for _ in readmes())
if problems == 0:
    print(f"OK {total} README files: links resolve, named paths exist, nothing points at a local machine")
else:
    print(f"FAIL {problems} problem(s) across {total} README files")
sys.exit(1 if (problems and "--check" in sys.argv) else 0)
