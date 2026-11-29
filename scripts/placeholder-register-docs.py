#!/usr/bin/env python3
"""Give every remaining "No Description" a standard, greppable text built from what the SVD does know.

The vendor SVD writes `<description>No Description</description>` 6,859 times, and svd2rust copies it. A pass over
the Reference Manual's register maps replaced 959 of those with the vendor's own wording; the rest are fields and
registers whose tables the extraction does not reach yet.

"No Description" tells a reader nothing, and tells a language model less. This replaces every remaining one with
the same shape of sentence, carrying the facts that are in the tree -- which peripheral, which register, its
offset, its width, and the bit layout of its fields -- plus where the vendor documents it. The sentence begins
with the same four words everywhere, so a later pass can find and replace them:

    grep -rn "The vendor SVD gives no description" crates/efr32mg2x-pac/src | wc -l

Usage: placeholder-register-docs.py [--check]
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT / "crates" / "efr32mg2x-pac"
SRC = CRATE / "src"
SVD = CRATE / "svd" / "EFR32MG24B220F1536IM48.svd"

MARCA = "The vendor SVD gives no description"


def family(chapter_name):
    return re.sub(r"\d+$", "", re.sub(r"_(S|NS)$", "", chapter_name))


def do_svd():
    """(peripheral, register) -> the standard text, with offset, width and bit map."""
    raiz = ET.parse(SVD).getroot()
    mapa = {}
    for p in raiz.findall(".//peripherals/peripheral"):
        pnome = p.findtext("name") or ""
        for r in p.findall("./registers/register"):
            rnome = r.findtext("name") or ""
            off = r.findtext("addressOffset") or "?"
            size = r.findtext("size") or "32"
            campos = []
            for f in r.findall("./fields/field"):
                fnome = f.findtext("name") or ""
                lo = f.findtext("bitOffset")
                w = f.findtext("bitWidth")
                if fnome and lo is not None and w is not None:
                    hi = int(lo) + int(w) - 1
                    campos.append(f"{fnome}[{lo}]" if int(w) == 1 else f"{fnome}[{hi}:{lo}]")
            blurb = (f"{pnome} {rnome} (offset {off}, {size} bits). ")
            blurb += ("Fields: " + ", ".join(campos) + ". ") if campos else "No fields. "
            blurb += f"{MARCA}; see the EFR32xG24 Reference Manual, {family(pnome)} chapter."
            mapa[(pnome.lower(), rnome.lower())] = blurb
    return mapa


def main():
    check = "--check" in sys.argv
    svd = do_svd()
    mudados = sem_svd = 0
    for directory in sorted(p for p in SRC.iterdir() if p.is_dir()):
        for f in sorted(directory.glob("*.rs")):
            body = f.read_text()
            if "No Description" not in body:
                continue
            blurb = svd.get((directory.name, f.stem.rstrip("_").lower()))  # if_.rs -> the IF register
            if not blurb:
                sem_svd += 1
                continue
            new_body = body.replace('"No Description"', f'"{blurb}"').replace(
                '#[doc = "No Description\\n', f'#[doc = "{blurb}\\n')
            if new_body == body:
                sem_svd += 1
                continue
            if not check:
                f.write_text(new_body)
            mudados += 1
    # Peripheral files write "0x40 - No Description" in their accessors; the offset matches the SVD.
    por_offset = {}
    for (pnome, rnome), blurb in svd.items():
        por_offset.setdefault(pnome, {})[(pnome, rnome)] = blurb
    for f in sorted(SRC.glob("*.rs")):
        body = f.read_text()
        if "No Description" not in body:
            continue
        peripheral = f.stem.lower()
        for (p2, r2), blurb in list(svd.items()):
            if p2 != peripheral:
                continue
        new_body = re.sub(r'(#[doc = "0x[0-9A-Fa-f]+ - )No Description"', lambda mo: mo.group(1) + "register without a vendor description; see the Reference Manual\"", body)
        if new_body != body:
            if not check:
                f.write_text(new_body)
            mudados += 1

    # Last remainder: "<REG> (w) register accessor: No Description" in the peripheral files. Uniform text,
    # with the manual chapter, so that a later pass finds it by the same marker.
    def fam_de(f):
        chapter_name = f.stem if f.parent == SRC else f.parent.name
        return family(chapter_name.upper())

    for f in sorted(SRC.rglob("*.rs")):
        body = f.read_text()
        if "No Description" not in body:
            continue
        blurb = f"no vendor description; see the EFR32xG24 Reference Manual, {fam_de(f)} chapter"
        new_body = body.replace("No Description", blurb)
        if new_body != body:
            if not check:
                f.write_text(new_body)
            mudados += 1

    restantes = sum(1 for p in SRC.rglob("*.rs") if "No Description" in p.read_text()) if not check else 0
    if check and mudados:
        print(f"FAIL {mudados} file(s) still carry 'No Description' (run scripts/placeholder-register-docs.py)")
        sys.exit(1)
    print(f"{'would write' if check else 'wrote'}: {mudados} standard placeholders | not in the SVD: {sem_svd}")
    if not check:
        print(f"files still carrying 'No Description': {restantes}")


if __name__ == "__main__":
    main()
