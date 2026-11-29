#!/usr/bin/env python3
"""libraries/ must stay testable on the host: no hardware in the closure of any of its crates."""
import json, subprocess, sys, pathlib

HARD = ("efr32mg24", "efr32mg2x-pac", "efr32mg2x-hal", "efr32mg2x-radio",
        "efr32mg2x-rail-sys", "motion-detection", "cortex-m", "sl-")

root = pathlib.Path(__file__).resolve().parent.parent

def meta():
    o = subprocess.run(["cargo", "metadata", "--format-version", "1"],
                       cwd=root, capture_output=True, text=True)
    if o.returncode:
        sys.exit("FAIL: cargo metadata: " + o.stderr.strip()[:200])
    return json.loads(o.stdout)

def verify(m, base):
    names = {p["id"]: p["name"] for p in m["packages"]}
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    failures, total = [], 0
    for p in m["packages"]:
        if not p["manifest_path"].startswith(str(base)):
            continue
        total += 1
        seen, stack = set(), [p["id"]]
        while stack:
            i = stack.pop()
            if i in seen:
                continue
            seen.add(i)
            stack.extend(d["pkg"] for d in nodes[i]["deps"])
        offenders = sorted(names[i] for i in seen if names[i].startswith(HARD))
        if offenders:
            failures.append((p["name"], offenders))
    return total, failures

def main():
    base = root / "libraries"
    total, failures = verify(meta(), base)
    for pkg_name, offenders in failures:
        print(f"FAIL  {pkg_name} reaches the hardware stack: {', '.join(offenders)}")
    if failures:
        print(f"VERDICT: FAIL ({len(failures)} of {total} libraries are not host-testable)")
        return 1
    print(f"OK  {total} libraries: nothing from the hardware stack in any closure")
    return 0

if __name__ == "__main__":
    sys.exit(main())
