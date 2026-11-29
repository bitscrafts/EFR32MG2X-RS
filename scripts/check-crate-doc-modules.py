#!/usr/bin/env python3
"""The front page lists the modules the crate has, and nothing else.

`cargo doc` with warnings denied catches a **link to a module that no longer exists** -- it renders `[`gpio`]` as a
broken intra-doc link. It cannot catch the other direction: a public module that exists and is simply absent from the
list. Measured on 2026-11-29, the HAL's front page named two modules that were gone (`gpio`, which is `pin` now, and a
`prelude` that never existed) and omitted nineteen that do -- among them `aes`, `burtc`, `pcnt`, `prs`, `record` and
`mvp`. A reader who trusts a module list gets a map with roads that are not there and no roads that are.

This check compares the two sets exactly: every `pub mod` in `lib.rs` appears in the `//! - [`name`]` list, in any order,
and every name in the list is a real module. It says nothing about the order or the wording -- that is the author's.

Usage: check-crate-doc-modules.py [--list] [crate-dir ...]
  no arguments: every crate directory under `crates/` that has a `src/lib.rs` and a module list.
  `--list`: print the two sets per crate even when they agree.
Exit 0 when every crate agrees; 1 on the first disagreement; 2 when there is nothing to check.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

PUB_MOD = re.compile(r"^pub mod (\w+)\s*;", re.M)
DOC_ITEM = re.compile(r"^//! - \[`(\w+)`\]", re.M)
# `pub use efr32mg2x_pac;` re-exports the PAC; it is a re-export, not a module the reader navigates to.
PUB_USE = re.compile(r"^pub use (\w+)", re.M)


def module_sets(lib: Path) -> tuple[set[str], set[str]]:
    text = lib.read_text()
    # Every `pub mod`, whether or not its file is on disk: a module declared with no file behind it is a defect this
    # check should show, not one it should quietly filter away. (The first version filtered by existence, and a control
    # with a partial copy then reported every documented module as phantom, which hid the case it was meant to prove.)
    declared = set(PUB_MOD.findall(text))
    declared |= {m for m in PUB_USE.findall(text) if (lib.parent / m).is_dir() or (lib.parent / f"{m}.rs").exists()}
    documented = set(DOC_ITEM.findall(text))
    return declared, documented


def crates(root: Path) -> list[Path]:
    return sorted(p for p in root.glob("crates/*/src/lib.rs") if p.is_file())


def main(argv: list[str]) -> int:
    show = "--list" in argv
    args = [a for a in argv if not a.startswith("--")]
    libs = crates(Path.cwd()) if not args else [Path(a) / "src" / "lib.rs" for a in args]
    libs = [p for p in libs if p.is_file() and DOC_ITEM.search(p.read_text())]
    if not libs:
        print("check-crate-doc-modules: no crate carries a module list, nothing to compare")
        return 2

    bad = 0
    for lib in libs:
        name = lib.parent.parent.name
        declared, documented = module_sets(lib)
        missing = sorted(declared - documented)
        phantom = sorted(documented - declared)
        if show:
            print(f"  {name}: {len(declared)} module(s), {len(documented)} documented")
        if missing or phantom:
            bad += 1
            print(f"  FAIL  {name}: the front page and `pub mod` disagree")
            for m in missing:
                print(f"          exists, not in the list: {m}")
            for m in phantom:
                print(f"          in the list, does not exist: {m}")
        elif show:
            print(f"  PASS  {name}: module list matches `pub mod` ({len(declared)})")

    if bad:
        print(f"  FAIL  crate doc: {bad} of {len(libs)} crate(s) disagree")
        return 1
    print(f"  PASS  crate doc: every module list matches `pub mod` ({len(libs)} crate(s))")
    return 0



if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
