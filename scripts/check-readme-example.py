#!/usr/bin/env python3
"""Compile the example printed in a crate's README, the way a stranger would use it.

Why this exists: efr32mg2x-pac 0.1.0 was published with a "smallest program" snippet that did
`use panic_halt as _;` while the dependency list above it had no panic-halt. Every check we had read the crate --
the gate built the crate's own examples, check-publishable read the README's links, the dry run compiled the
package -- and none of them read the two blocks as a pair. A reader pasting the snippet got:

    error[E0432]: unresolved import `panic_halt`
    error: `#[panic_handler]` function required, but not found

The crate is patched to the working tree, not fetched from crates.io. Two reasons, both learned the hard way:
the version in the README is the one about to be published, so the registry does not have it yet (this check
failed with "failed to select a version for the requirement `^0.1.1`" the first time it ran on a bumped tree),
and compiling the tree is the stronger claim -- it tests the code that is going out, not the code that went out
last time.

Usage: check-readme-example.py <README> <dir> [--target <triple>]
Exit 0 when the snippet builds, 1 when it does not (with the compiler's own words on stdout).
"""
import re
import subprocess
import sys
from pathlib import Path


def blocks(text):
    return re.findall(r"```([\w,]*)\n(.*?)```", text, re.S)


def crate_name(crate_dir):
    m = re.search(r'^name\s*=\s*"([^"]+)"', (crate_dir / "Cargo.toml").read_text(), re.M)
    return m.group(1) if m else None


def main():
    if len(sys.argv) < 3:
        print("usage: check-readme-example.py <README> <dir> [--target <triple>]")
        return 2
    readme = Path(sys.argv[1]).resolve()
    dest = Path(sys.argv[2])
    target = sys.argv[sys.argv.index("--target") + 1] if "--target" in sys.argv else None
    crate_dir = readme.parent

    text = readme.read_text()
    bs = blocks(text)
    deps = next((b for lang, b in bs if lang.startswith("toml") and "[dependencies]" in b), None)
    code = next((b for lang, b in bs if lang.startswith("rust") and "no_main" in b), None)
    if deps is None or code is None:
        print("FAIL: the README has no [dependencies] block paired with a no_main program")
        return 1

    name = crate_name(crate_dir)
    patch = ""
    if name:
        patch = (
            "\n[patch.crates-io]\n"
            f'# the version in the README is the one being published, so it is not on the registry yet\n'
            f'{name} = {{ path = "{crate_dir.as_posix()}" }}\n'
        )

    (dest / "src").mkdir(parents=True, exist_ok=True)
    (dest / "Cargo.toml").write_text(
        '[package]\nname = "readme-example-check"\nversion = "0.0.0"\nedition = "2021"\n\n'
        + deps.strip() + patch
    )
    (dest / "src" / "main.rs").write_text(code)

    cmd = ["cargo", "build"]
    if target:
        cmd += ["--target", target]
    r = subprocess.run(cmd, cwd=dest, capture_output=True, text=True)
    if r.returncode == 0:
        print("OK: the README's example builds against this tree")
        return 0
    for line in (r.stderr or "").splitlines():
        if line.startswith("error"):
            print(line)
    print("FAIL: the README's example does not build")
    return 1


if __name__ == "__main__":
    sys.exit(main())
