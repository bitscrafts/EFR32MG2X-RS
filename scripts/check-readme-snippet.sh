#!/usr/bin/env bash
# The README's first Rust example must compile. The README is what docs.rs shows first, and it is generated from a
# template -- so it can rot like any other hand-written snippet, and did: measured 2026-11-28, the HAL's minimal
# example imported `Clocks`, `ClockConfig`, `HfxoConfig`, `LfxoConfig`, `delay::Delay` and `pac` and used none of
# them, and declared `let mut board` that was never mutated. Under `deny(warnings)` -- which is what a careful
# reader has -- it does not compile at all.
#
# Why a script and not a doctest: the HAL is `no_std` plus Cortex-M assembly, so `cargo test --doc` cannot build it
# on the host and the crate has no doctests at all. The snippet is therefore compiled here, for the real target,
# with `deny(warnings)`, in a scratch crate that depends on the HAL by path.
#
# `--self-test` compiles a snippet that must fail. A check that cannot fail is not a check.
set -u

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
README="${RAIZ}/crates/efr32mg2x-hal/README.md"
HAL="${RAIZ}/crates/efr32mg2x-hal"
TARGET="${TARGET:-thumbv8m.main-none-eabihf}"
export TMPDIR="${TMPDIR:-/projects/_tmp/tmp}"
# A checkout on a CI runner has no /projects scratch -- this path exists only on the author's machine. Falling back
# to the system temp keeps the check running there instead of dying inside `mktemp`, which is what made the gate red
# on every push from 2026-11-28 while it passed here.
# Existence is not enough: the directory must be writable, and `mktemp` reads TMPDIR itself, so an unusable TMPDIR has
# to be unset before asking for a new one or the fallback fails the same way the original did.
if [ ! -d "$TMPDIR" ] || [ ! -w "$TMPDIR" ]; then
    unset TMPDIR
    TMPDIR="$(mktemp -d)"
fi
export TMPDIR
mkdir -p "${TMPDIR}"

bancada() {  # $1 = file holding the snippet; $2 = working dir
    local snippet="$1" dir="$2"
    mkdir -p "${dir}/src"
    cat > "${dir}/Cargo.toml" <<EOF
[package]
name = "readme-snippet"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
efr32mg2x-hal = { path = "${HAL}", features = ["rt"] }
cortex-m = { version = "0.7", features = ["critical-section-single-core"] }
cortex-m-rt = "0.7"
panic-halt = "0.2"

[profile.release]
opt-level = "s"
EOF
    # `deny(warnings)` is the point: the snippet a reader copies must be clean, not merely accepted.
    { printf '#![deny(warnings)]\n'; cat "${snippet}"; } > "${dir}/src/main.rs"
    CARGO_TARGET_DIR="${TMPDIR}/readme-snippet-target" \
        cargo build --release --target "${TARGET}" --manifest-path "${dir}/Cargo.toml" \
        > "${dir}/build.log" 2>&1
}

if [ "${1:-}" = "--self-test" ]; then
    D="$(mktemp -d "${TMPDIR}/snippet-self.XXXXXX")"
    cat > "${D}/broken.rs" <<'EOF'
#![no_std]
#![no_main]
use cortex_m_rt::entry;
use efr32mg2x_hal::board::Board;
use efr32mg2x_hal::pac;          // unused: the control must fail on exactly this kind of rot
use panic_halt as _;
#[entry]
fn main() -> ! {
    let board = Board::take().expect("peripherals taken twice");
    let mut delay = board.delay();
    let led = board.output_on(efr32mg2x_hal::pin::Port::A, 7, true);
    loop { led.on(); delay.delay_ms(500); }
}
EOF
    if bancada "${D}/broken.rs" "${D}/crate"; then
        echo "  FAIL  the control compiled -- this check cannot fail, so it proves nothing"
        exit 1
    fi
    grep -q 'unused import' "${D}/crate/build.log" || { echo "  FAIL  the control failed for the wrong reason:"; tail -5 "${D}/crate/build.log"; exit 1; }
    echo "  PASS  a snippet with an unused import is refused"
    echo "  PASS  the README's first example is compiled with deny(warnings)"
    exit 0
fi

[ -f "${README}" ] || { echo "FAIL  no README at ${README}"; exit 1; }

D="$(mktemp -d "${TMPDIR}/snippet.XXXXXX")"
# The first ```rust fence of the README, which is the example a newcomer copies.
awk '/^```rust$/{f=1;next} f&&/^```$/{exit} f' "${README}" > "${D}/snippet.rs"
[ -s "${D}/snippet.rs" ] || { echo "FAIL  ${README} has no rust example"; exit 1; }

if bancada "${D}/snippet.rs" "${D}/crate"; then
    echo "PASS  the README's first example compiles for ${TARGET} with deny(warnings) ($(wc -l < "${D}/snippet.rs") lines)"
    exit 0
fi
echo "FAIL  the README's first example does not compile:"
grep -E '^(error|warning)' -A3 "${D}/crate/build.log" | head -20 | sed 's/^/      /'
exit 1
