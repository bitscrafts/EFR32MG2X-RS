#!/bin/bash
# A library does not export bare names into a product's namespace.
#
# `#[no_mangle]` in a dependency is a symbol the product cannot rename and may already own. Five such statics
# (`WAITS_TXBL`, `LAST_STATUS`, `LAST_IF`, `LAST_WAIT`, `WAITS_TXC`) were exported from this HAL for SWD diagnostics:
# every product linking the crate carried them, in writable memory, under names any program might use. A product with
# its own `LAST_STATUS` gets either a link error or two writers of one symbol.
#
# The rule: every `#[no_mangle]` item **the library** declares carries the `HAL_` prefix. Examples are exempt -- each is
# its own binary, and their vectors are the product's to own.
#
# Usage: scripts/check-no-mangle-names.sh [--self-test]

set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/crates/efr32mg2x-hal/src"
falhas=0

if [ "${1:-}" = "--self-test" ]; then
    # The check must refuse a bare name. Without this, a rule that never fires reads exactly like a rule that passes.
    tmp=$(mktemp -d)
    mkdir -p "$tmp/src"
    printf '#[no_mangle]\nstatic LAST_STATUS: u32 = 0;\n' > "$tmp/src/lib.rs"
    if "$0" --root "$tmp" >/dev/null 2>&1; then
        echo "FAIL  self-test: a bare #[no_mangle] static was accepted"
        falhas=$((falhas + 1))
    else
        echo "PASS  self-test: a bare #[no_mangle] static is refused"
    fi
    rm -rf "$tmp"
fi

[ "${1:-}" = "--root" ] && SRC="$2/src"

# Every `#[no_mangle]` item and the identifier on the line(s) after it.
while IFS= read -r linha; do
    ficheiro=${linha%%:*}
    resto=${linha#*:}
    numero=${resto%%:*}
    # A declaração vem na linha seguinte (ou duas, com atributos pelo meio).
    nome=$(sed -n "$((numero + 1)),$((numero + 3))p" "$ficheiro" \
        | grep -oE '(static|fn|const) +[A-Za-z_][A-Za-z0-9_]*' \
        | head -1 | awk '{print $2}')
    [ -z "$nome" ] && continue
    case "$nome" in
        HAL_*) ;;
        *)
            echo "FAIL  ${ficheiro#$ROOT/}:$numero exports '$nome' without the HAL_ prefix"
            falhas=$((falhas + 1))
            ;;
    esac
done < <(grep -rn --include='*.rs' '^#\[no_mangle\]' "$SRC" 2>/dev/null)

# As notas de documentação (`//!`) citam `#[no_mangle]` em exemplos de código; contam como documentação, não como
# exportação, e o grep acima só apanha linhas que começam pelo atributo.
total=$(grep -rn --include='*.rs' -c '^#\[no_mangle\]' "$SRC" 2>/dev/null | awk -F: '{s+=$2} END {print s+0}')

if [ "$falhas" -eq 0 ]; then
    echo "PASS  no-mangle: all $total exported symbol(s) in the HAL carry the HAL_ prefix"
    exit 0
fi
echo "FAIL  no-mangle: $falhas symbol(s) without a prefix"
exit 1
