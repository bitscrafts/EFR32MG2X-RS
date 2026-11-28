#!/usr/bin/env bash
# Refuse a handle that owns a peripheral block and can be duplicated.
#
# Why this exists: `microphone::Converter` derived `Clone, Copy` until 2026-11-28. `Board::converter` hands the
# converter out once, through the claim table -- and a copy of the returned handle walked straight past it, so two
# owners of one IADC's configuration could exist and the last writer won with nothing saying so. The claim table was
# decorative for the one type nobody re-read.
#
# A rule in a document gets broken; this is the check. It looks for the shape rather than the name: a public struct
# whose body holds a PAC block, a `Peripheral`, or a `&'static ...RegisterBlock`, with `Copy` or `Clone` in its derive.
#
# Exit codes: 0 clean, 1 finding, 2 misuse.
set -uo pipefail

raiz="${1:-crates/efr32mg2x-hal/src}"
[ -d "$raiz" ] || { echo "not a directory: $raiz" >&2; exit 2; }

python3 - "$raiz" <<'PY'
import pathlib, re, sys

raiz = pathlib.Path(sys.argv[1])
achados = []

# Supressoes explicitas, cada uma com a razao que a sustenta. Uma entrada que deixe de corresponder a um achado real
# faz o script falhar: uma allowlist que apodrece silenciosamente e' a mesma doenca que ela devia curar.
ALLOW = {
    ("clock/clocks.rs", "Clocks"):
        "read-only: it carries the measured frequencies, has no method that writes a register, so a copy "
        "duplicates a snapshot and not a claim",
}
usadas = set()
for f in sorted(raiz.rglob("*.rs")):
    texto = f.read_text()
    # um struct publico, com a derivacao imediatamente acima (se houver) e o corpo
    for m in re.finditer(r'(?ms)^(?P<antes>(?:^#\[[^\n]*\]\n|^///[^\n]*\n)*)pub struct (?P<nome>\w+)\s*\{(?P<corpo>[^}]*)\}', texto):
        corpo = m.group("corpo")
        if not re.search(r'pac::|Peripheral|RegisterBlock', corpo):
            continue
        derive = re.search(r'#\[derive\(([^)]*)\)\]', m.group("antes"))
        if derive and re.search(r'\b(Copy|Clone)\b', derive.group(1)):
            chave = (str(f.relative_to(raiz)), m.group("nome"))
            if chave in ALLOW:
                usadas.add(chave)
                continue
            linha = texto[: m.start()].count("\n") + 1
            achados.append((str(f), linha, m.group("nome"), derive.group(1).strip()))

for f, linha, nome, der in achados:
    print(f"FAIL  {f}:{linha}: `{nome}` owns a block and derives `{der}` -- a copy of a claimed handle escapes the claim table")
podres = sorted(set(ALLOW) - usadas)
for f, nome in podres:
    print(f"FAIL  allowlist entry `{f}:{nome}` no longer matches a finding -- remove it or explain it again")
if podres:
    sys.exit(1)

if achados:
    print(f"VERDICT: FAIL {len(achados)} handle(s) can be duplicated")
    sys.exit(1)
print(f"VERDICT: PASS no handle that owns a block can be duplicated ({raiz})")
PY
