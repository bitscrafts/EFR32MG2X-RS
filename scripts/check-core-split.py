#!/usr/bin/env python3
"""A moved core lives in the HAL; the library compiles it by #[path]; there is one copy.

Counting "lines of its own" means counting *code*, and declarations are not code. Measured 2026-11-28: the first
version of this check called `libraries/i2c-core` a copy because of `pub mod sim;`, and `libraries/aes-core` a copy
because of a `pub use ...::{a, b, c};` whose continuation lines do not begin with `pub use`. Both are one-item
declarations, exactly what a shim is made of. The self-test now carries both as cases that must PASS, next to the
real copy that must FAIL -- because the way to loosen a check safely is to leave it failing on the thing it exists
to catch.

The item that uses this (C1) exists because the HAL cannot be published while it depends on
`libraries/` crates by path. The fix moves the source into the HAL and leaves the library as a
harness that compiles that same file, so the host tests keep running and nothing is duplicated.

`--self-test` builds three fixtures in a temp dir and requires: a good shim passes, a copy fails,
a missing target fails. A check without that control is a check that can pass while broken.
"""
import re, sys, tempfile, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHIM_LIMIT = 0  # a shim has not one line of code: only the #[path], the mod and the pub use

def count_code(text: str) -> list[str]:
    """The lines that are code, not the shim's own declarations.

    A `pub use` may span lines, and only its first line carries the keyword; a `pub mod` declares a module as
    surely as `mod` does. Both are the shim's business, so both are skipped -- a multi-line re-export is tracked
    until its terminating semicolon rather than judged line by line.
    """
    code, in_use, in_test, braces = [], False, False, 0
    for line in text.splitlines():
        stripped = line.strip()
        if in_test:
            # A test module is a harness, not a second copy: it is compiled by `cargo test` and by nothing else.
            braces += line.count("{") - line.count("}")
            if braces <= 0:
                in_test = False
            continue
        if stripped == "#[cfg(test)]":
            in_test = True
            braces = 0
            continue
        if in_use:
            if stripped.endswith(";"):
                in_use = False
            continue
        if not stripped or stripped.startswith(("//", "#!", "#[path", "#[")):
            continue
        if stripped.startswith(("mod ", "pub mod ", "pub use ", "pub(crate) use ", "use ")):
            in_use = not stripped.endswith(";")
            continue
        code.append(line)
    return code


def check_library(lib: pathlib.Path, root: pathlib.Path):
    """Returns (ok, message). A crate with no #[path] has not been moved: that is not an error."""
    text = lib.read_text()
    m = re.search(r'#\[path\s*=\s*"([^"]+)"\]', text)
    if not m:
        return True, "not moved"
    target = (lib.parent / m.group(1)).resolve()
    if not target.is_file():
        return False, f"{lib} names a file that does not exist: {m.group(1)}"
    expected = (root / "crates" / "efr32mg2x-hal" / "src").resolve()
    if expected not in target.parents:
        return False, f"{lib} compiles {target}, which is outside crates/efr32mg2x-hal/src"
    useful = count_code(text)
    if len(useful) > SHIM_LIMIT:
        return False, f"{lib} holds code of its own ({len(useful)} lines); it must be a shim"
    return True, f"shim -> {target.relative_to(root)}"

def run(root: pathlib.Path):
    libs = sorted((root / "libraries").glob("*/src/lib.rs"))
    moved, declared, failures = 0, [], []
    for lib in libs:
        # A library that is an independent reference implementation -- an oracle the hardware is checked against -- is
        # not a moved core, and the rule above does not describe it. That is declared in a file beside its manifest,
        # so the exemption is a line in a diff rather than an inference: delete the file and this check asks again.
        exemption = lib.parent.parent / "REFERENCE_IMPLEMENTATION"
        if exemption.is_file():
            reason = " ".join(exemption.read_text().split())[:200]
            declared.append(f"{lib.parent.parent.name}: {reason}")
            continue
        ok, msg = check_library(lib, root)
        if not ok:
            failures.append(msg)
        elif msg != "not moved":
            moved += 1
    return moved, declared, failures

def self_test():
    with tempfile.TemporaryDirectory() as td:
        r = pathlib.Path(td)
        core = r / "crates" / "efr32mg2x-hal" / "src" / "core"
        core.mkdir(parents=True)
        (core / "spi.rs").write_text("pub fn sdiv(x: u32) -> u32 { x }\n")
        lib = r / "libraries" / "spi-core" / "src"
        lib.mkdir(parents=True)
        good = '#[path = "../../../crates/efr32mg2x-hal/src/core/spi.rs"]\nmod spi;\npub use spi::*;\n'  # dead-path-ok: self-test fixture, must not exist
        cases = [
            ("good", good, True),
            ("copy", good + "pub fn sdiv(x: u32) -> u32 { x }\n", False),
            ("missing", '#[path = "../../../crates/efr32mg2x-hal/src/core/nothing.rs"]\nmod nothing;\n', False),  # dead-path-ok: self-test fixture, must not exist
            ("outside", '#[path = "/etc/hostname"]\nmod nothing;\n', False),
            # Declarations are not code: a submodule and a re-export that wraps are what a shim legitimately holds.
            ("declares_a_module", good + "pub mod sim;\n", True),
            ("multi_line_reuse", good + "pub use spi::{one, two,\n    three, four};\n", True),
            # ... and a real line of code after them is still a copy.
            ("code_after_the_declarations",
             good + "pub mod sim;\npub use spi::{one, two};\nconst LIMIT: u32 = 4;\n", False),
            # A harness is what this crate becomes: the host tests live beside the shim and are not a second copy.
            ("with_a_test",
             good + "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sum() { assert_eq!(1 + 1, 2); }\n}\n",
             True),
            # ... and the same code outside a test block is still a copy.
            ("code_after_the_test",
             good + "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\nconst LIMIT: u32 = 4;\n",
             False),
        ]
        for name, content, expected in cases:
            (lib / "lib.rs").write_text(content)
            ok, msg = check_library(lib / "lib.rs", r)
            status = "PASS" if ok == expected else "FAIL"
            print(f"  {status}  {name}: {msg}")
            if ok != expected:
                return 1
    print("  OK: the check fails on a copy, on a missing target and on a path outside the tree, and accepts the")
    print("      declarations a shim is made of")
    return 0

if __name__ == "__main__":
    if "--self-test" in sys.argv:
        sys.exit(self_test())
    moved, declared, failures = run(ROOT)
    for d in declared:
        print(f"REFERENCE  {d}")
    for f in failures:
        print(f"FAIL  {f}")
    if failures:
        print(f"VERDICT: FAIL ({len(failures)} problem(s))")
        sys.exit(1)
    print(f"OK: {moved} core(s) moved, one copy each; {len(declared)} reference implementation(s) declared")
