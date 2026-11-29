#!/usr/bin/env python3
"""Every module file follows the template for its kind, and no new deviation is allowed.

Four templates now describe the four files a module may have -- `mod.rs`, `types.rs`, `traits.rs`, `README.md` -- and a
template nobody checks is a suggestion. This check reads each module's files and asks two things: does the leading `//!`
block carry the headings the template prescribes, and is the file's first line a sentence that names the module.

The tree is not compliant today, and pretending otherwise would mean writing thirty-one files by hand before the rule
could be checked at all. So the offenders are listed in `scripts/module-shape-allowlist.txt` by path, the check refuses
any deviation that is not on that list, and it refuses an entry whose file has since been fixed -- the list can only
shrink, the same rule the HAL layering allowlist follows.

    python3 scripts/check-module-shape.py                # report
    python3 scripts/check-module-shape.py --write-allowlist   # seed the list from today's tree
    python3 scripts/check-module-shape.py --self-test    # prove the headings are the ones being read
"""
from __future__ import annotations

import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/efr32mg2x-hal/src"
ALLOWLIST = ROOT / "scripts/module-shape-allowlist.txt"

# The headings each kind of file must carry, taken from the template of the same name.
HEADINGS = {
    "mod.rs": ["## What it is", "## What it guarantees", "## What it does not do", "## The registers it touches"],
    "types.rs": ["## What is here and why it is not in `mod.rs`", "## What the types mean", "## What a caller may assume"],
    "traits.rs": ["## What this file is for", "## Why the error type is what it is", "## What the implementation does not do"],
}


def doc_block(path: Path) -> list[str]:
    """The leading `//!` lines of a file, and nothing else: the block that opens the file."""
    out: list[str] = []
    for line in path.read_text().splitlines():
        if line.startswith("//!"):
            out.append(line[3:].strip())
        elif out and line.strip() == "":
            continue
        else:
            break
    return out


def missing(path: Path) -> list[str]:
    kind = path.name
    if kind not in HEADINGS:
        return []
    block = doc_block(path)
    if not block:
        return ["no leading `//!` block"]
    faltam = [h for h in HEADINGS[kind] if h not in block]
    if not block[0]:
        faltam.append("the first line is empty")
    elif path.parent.name not in block[0]:
        faltam.append(f"the first line does not name the module `{path.parent.name}`")
    return faltam


def scan() -> dict[str, list[str]]:
    out: dict[str, list[str]] = {}
    for path in sorted(SRC.glob("*/*.rs")):
        if path.name not in HEADINGS:
            continue
        bad = missing(path)
        if bad:
            out[str(path.relative_to(ROOT))] = bad
    return out


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        # 1. a compliant file passes, a file missing one heading is refused -- so the headings are really being read
        bom = "//! usart: what it owns.\n//!\n" + "\n".join(f"//! {h}\n//!" for h in HEADINGS["mod.rs"])
        tmp = ROOT / "scripts/__shape_selftest/usart"
        tmp.mkdir(parents=True, exist_ok=True)
        (tmp / "mod.rs").write_text(bom)
        assert missing(tmp / "mod.rs") == [], missing(tmp / "mod.rs")
        (tmp / "mod.rs").write_text(bom.replace("## What it does not do", "## Something else"))
        assert missing(tmp / "mod.rs") == ["## What it does not do"], missing(tmp / "mod.rs")
        # 2. a file with no doc block at all is refused, not silently skipped
        (tmp / "mod.rs").write_text("use crate::pac;\n")
        assert missing(tmp / "mod.rs") == ["no leading `//!` block"]
        # The scratch tree is created by this test on every run and holds nothing else; the guard makes the removal
        # refuse unless it is exactly that directory, so a mistyped path cannot reach the source tree.
        assert tmp.parent.name == "__shape_selftest", tmp.parent
        shutil.rmtree(tmp.parent)
        print("PASS  self-test: a full block passes, a missing heading and an absent block are both refused")
        return 0

    encontrados = scan()
    if "--write-allowlist" in argv:
        ALLOWLIST.write_text("\n".join(sorted(encontrados)) + "\n" if encontrados else "")
        print(f"wrote {len(encontrados)} entr(ies) to {ALLOWLIST.relative_to(ROOT)}")
        return 0

    permitidos = set(ALLOWLIST.read_text().split()) if ALLOWLIST.exists() else set()
    novos = {p: r for p, r in encontrados.items() if p not in permitidos}
    corrigidos = sorted(permitidos - set(encontrados))
    for p, razoes in sorted(novos.items()):
        print(f"  FAIL  {p}: {', '.join(razoes)}")
    for p in corrigidos:
        print(f"  FAIL  {p} follows its template now -- remove it from the allowlist")
    if novos or corrigidos:
        print(
            f"FAIL  module shape: {len(novos)} new deviation(s), {len(corrigidos)} stale allowlist entr(ies), "
            f"{len(permitidos)} still to fix"
        )
        return 1
    print(f"PASS  module shape: no new deviation ({len(permitidos)} file(s) still to bring to the template)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
