#!/usr/bin/env python3
"""Every module README has the same six sections, in the same order, under one `#` title.

30 of the 31 module READMEs already carried these sections on 2026-11-29 -- the de-facto standard was there, in the
content, and what was missing was the form: fourteen files used `#` for their section titles, so the same page rendered as
six top-level headings in one module and six second-level in the next.

    python3 scripts/check-module-readme.py            # report every module that deviates
    python3 scripts/check-module-readme.py --self-test # prove it can fail
"""
from __future__ import annotations
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/efr32mg2x-hal/src"
BASE = ["what it is", "api at a glance", "registers it touches", "what was measured",
        "what is not proven", "using it"]


def modules() -> list[str]:
    return re.findall(r"^pub mod (\w+);", (SRC / "lib.rs").read_text(), re.M)


def faults(text: str) -> list[str]:
    out = []
    h1 = len(re.findall(r"^# ", text, re.M))
    h2 = [s.strip().lower() for s in re.findall(r"^## (.+)$", text, re.M)]
    if h1 != 1:
        out.append(f"{h1} `#` titles, expected 1")
    missing = [s for s in BASE if s not in h2]
    if missing:
        out.append("missing sections: " + ", ".join(missing))
    order = [s for s in h2 if s in BASE]
    if order != [s for s in BASE if s in order]:
        out.append("sections out of order")
    return out


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        good = "# m\n\n" + "\n\n".join(f"## {s}\n\ntext" for s in BASE) + "\n"
        assert faults(good) == [], faults(good)
        assert faults(good.replace("## what it is", "# what it is")), "a second `#` must be refused"
        assert faults(good.replace("## using it", "## using it\n\n## what is not proven")), "order must be checked"
        assert faults("# m\n\n## What it is\n"), "a missing section must be refused"
        print("PASS  self-test: a second title, a reordered section and a missing section are all refused")
        return 0
    bad = 0
    for m in modules():
        p = SRC / m / "README.md"
        f = faults(p.read_text()) if p.exists() else ["no README.md"]
        if f:
            bad += 1
            print(f"  FAIL  {m}: " + "; ".join(f))
    if bad:
        print(f"FAIL  {bad} module README(s) deviate from the template")
        return 1
    print(f"PASS  every module README follows the template ({len(modules())} module(s))")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
