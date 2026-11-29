#!/usr/bin/env python3
"""Every path named in code, in an agent file or in a README points at something that exists.

The gate learned this the hard way on 2026-11-29: fourteen modules became `<module>/mod.rs`, and the checks that existed
caught three of the consequences -- a `#[path]` include in `libraries/record-core`, a hand-written link in the crate
README template, a generated README's module list. They missed ninety-nine references across twenty-seven files, because
`check-readmes.py` only looks at READMEs and nothing looked at prose, scripts or example comments.

A path is not a claim: it is the address of the code the text is discussing, and an address that 404s protects nothing.

**What this check reads, and what it deliberately does not.** A reference is checked where the document asserts the tree
as it is now: `*.rs`, `*.sh`, `*.py`, `*.toml`, `README.md`, `AGENTS.md`, `CLAUDE.md`. It is *not* checked in `docs/` prose,
because a design document writes the layout it proposes -- `docs/02-architecture/RADIO_ARCHITECTURE.md` names
`src/radio/ble/types.rs` as a plan, and a check that refuses plans is a check people learn to ignore. A file that asserts  # dead-path-ok: example and self-test fixture, must not exist
a path that is not there fails; a document that proposes one does not.

    python3 scripts/check-dead-paths.py                # report
    python3 scripts/check-dead-paths.py --self-test    # prove it can fail, and that it passes what exists
"""
from __future__ import annotations
import re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP = ("_trash/", "_tmp/", "docs/99-archive/", "target/")
CODE = {".rs", ".sh", ".py", ".toml", ".yml", ".yaml"}
ASSERTS = {"README.md", "AGENTS.md", "CLAUDE.md"}
PAT = re.compile(r"((?:crates/[\w-]+/|libraries/[\w-]+/)?src/[\w/]+\.rs)\b")


def checked(f: str) -> bool:
    """Code, agent files and a README outside `docs/`. A book or an architecture note proposes a layout (`src/gpio/mod.rs`  # dead-path-ok: example and self-test fixture, must not exist
    is the module the book is asking for), and a check that refuses proposals is one people route around."""
    p = Path(f)
    if f.startswith("docs/"):
        return False
    return p.suffix in CODE or p.name in ASSERTS


def tracked() -> list[str]:
    out = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True).stdout
    return [f for f in out.split("\n") if f and not f.startswith(SKIP) and checked(f)]


def crate_roots() -> list[Path]:
    return [p.parent for p in ROOT.glob("crates/*/Cargo.toml")] + [p.parent for p in ROOT.glob("libraries/*/Cargo.toml")]


def resolve(ref: str, roots: list[Path] | None = None) -> bool:
    """Alive if it resolves from the repo root, or from any crate root -- the way prose writes a crate-relative path."""
    roots = crate_roots() if roots is None else roots
    if (ROOT / ref).exists():
        return True
    return any((r / ref).exists() for r in roots)


def scan(files: list[str], roots: list[Path] | None = None) -> list[tuple[str, int, str]]:
    roots = crate_roots() if roots is None else roots
    dead = []
    for f in files:
        p = ROOT / f
        if not p.exists():
            continue
        try:
            text = p.read_text()
        except (UnicodeDecodeError, OSError):
            continue
        for i, line in enumerate(text.splitlines(), 1):
            if "dead-path-ok:" in line:
                continue
            for m in PAT.finditer(line):
                if not resolve(m.group(1), roots):
                    dead.append((f, i, m.group(1)))
    return dead


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        roots = crate_roots()
        # 1. a path that exists resolves (the control that must pass)
        assert resolve("crates/efr32mg2x-hal/src/lib.rs", roots), "a path that exists must resolve"
        assert resolve("src/pin/mod.rs", roots), "a module directory must resolve from its crate root"
        # 2. a path that does not exist is refused (the control that must fail)
        assert not resolve("src/__self_test_absent.rs", roots), "a path that does not exist must be refused"  # dead-path-ok: example and self-test fixture, must not exist
        # 3. the scanner must see it in a line of a file, not only inside resolve()
        tmp = ROOT / "scripts/__self_test_dead_path.rs"
        tmp.write_text("// see src/__self_test_absent.rs\n// and pin/mod.rs\n")  # dead-path-ok: example and self-test fixture, must not exist
        try:
            dead = scan(["scripts/__self_test_dead_path.rs"], roots)
        finally:
            tmp.unlink()
        assert len(dead) == 1 and "__self_test_absent" in dead[0][2], dead  # dead-path-ok: example and self-test fixture, must not exist
        # 4. a design document is out of the sweep
        assert not checked("docs/02-architecture/RADIO_ARCHITECTURE.md"), "plans are not assertions"
        assert not checked("docs/06-book/README.md"), "a book is a plan too"
        print("PASS  self-test: exists passes, absent fails, and a design document is out of scope")
        return 0

    dead = scan(tracked())
    if dead:
        for f, i, ref in dead[:20]:
            print(f"  FAIL  {f}:{i}  {ref} does not exist")
        if len(dead) > 20:
            print(f"  ... {len(dead) - 20} more")
        print(f"FAIL  {len(dead)} reference(s) in code, an agent file or a README point at a file that is not there")
        return 1
    print("PASS  every src path asserted in code, agent files and READMEs resolves")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
