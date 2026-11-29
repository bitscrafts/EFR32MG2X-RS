#!/usr/bin/env python3
"""Extract every register description from the EFR32xG24 Reference Manual.

Why: the vendor SVD carries `<description>No Description</description>` for 6,859 register structs, and
svd2rust copies it faithfully, so docs.rs shows "No Description" for almost every register in the crate. The
manual has the real ones, in the "Register Map" table of each peripheral chapter:

    Offset   Name              Type   Description
    0x010    ACMP_CTRL         RW     Control Register

Output: JSON on stdout, {"ACMP_CTRL": "Control Register", ...}, plus a count of what could not be resolved.

STATE (2026-11-18): the extraction works -- ACMP_CTRL -> "Control Register", CMU_CLKEN0 -> "Clock Enable
Register 0" -- but it covers 294 registers from 31 chapters, and the manual has 103 chapters. Still missing:
(a) matching the chapters whose "Register Map" carries another title, (b) reading every page of each table
rather than two (the GPIO ones span four), (c) applying the map to the 1 681 files. Do NOT use the JSON as if
it were complete.

Usage: python3 scripts/rm-register-map.py [--saida path.json]
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RM = ROOT / "docs" / "vendor" / "efr32xg24-rm.pdf"

# The PDF gives every table cell on its own line, so this works on the token stream, not on lines:
# 0x010 / ACMP_CTRL / RW / [short label] / Control Register
OFFSET = re.compile(r"^0x[0-9A-Fa-f]{2,3}$")
REG_NAME = re.compile(r"^[A-Z][A-Z0-9_]{2,30}$")
TIPO = re.compile(r"^(R|W|RW|R/W)$")


def registos_do_texto(tokens):
    """Yield (register name, description) from a page's token stream."""
    i = 0
    while i < len(tokens):
        if OFFSET.match(tokens[i]) and i + 3 < len(tokens) and REG_NAME.match(tokens[i + 1]):
            reg_name = tokens[i + 1]
            j = i + 2
            if j < len(tokens) and TIPO.match(tokens[j]):
                j += 1
                # a short field name in the Type column ("ENABLE", "CONFIG") may follow
                if j < len(tokens) and re.fullmatch(r"[A-Z][A-Z0-9_]{1,14}", tokens[j]):
                    j += 1
                if j < len(tokens):
                    desc = tokens[j].strip()
                    if desc and not OFFSET.match(desc) and not desc.lower().startswith("reserved"):
                        yield reg_name, desc
                        i = j
        i += 1


def capitulos(toc):
    """Level-2 entries that are a peripheral chapter: 'ACMP - Analog Comparator'."""
    for lvl, titulo, pag in toc:
        m = re.match(r"^(?:[\d.]+\s+)?([A-Z][A-Z0-9_]{1,11})\s+-\s+(.+)$", titulo.strip())
        if m and lvl <= 2:
            yield m.group(1), pag


def main():
    import pymupdf

    d = pymupdf.open(RM)
    toc = d.get_toc()
    mapa = {}
    capitulos_lidos = 0
    for sigla, pag in capitulos(toc):
        # each chapter's register map is the section that starts with "<n>.x  <SIGLA> Register Map"
        page_index = None
        for lvl, titulo, p in toc:
            if f"{sigla} Register Map" in titulo:
                page_index = p
                break
        if not page_index:
            continue
        capitulos_lidos += 1
        page_text = d[page_index - 1].get_text() + "\n" + (d[page_index].get_text() if page_index < d.page_count else "")
        tokens = [l.strip() for l in page_text.splitlines() if l.strip()]
        for reg_name, desc in registos_do_texto(tokens):
            mapa.setdefault(reg_name, desc)
    saida = {"registos": mapa}
    destino = None
    if "--saida" in sys.argv:
        destino = Path(sys.argv[sys.argv.index("--saida") + 1])
        destino.write_text(json.dumps(saida, ensure_ascii=False, indent=1))
        print(f"{len(mapa)} registers from {capitulos_lidos} chapters -> {destino}", file=sys.stderr)
    else:
        print(json.dumps(saida, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
