#!/usr/bin/env bash
# A DMA destination must be `static`. This checks that the compiler says so, and that the control still compiles.
#
# Why this is a compile check and not a test: the defect was in a signature. `Transfer` and `Pending` held `&'a mut [T]`
# and stopped the channel in `Drop`, which reads as safe until `core::mem::forget` is applied to them -- `forget` is
# safe, it removes the `Drop`, and the borrow ends anyway, so the caller may hand the same memory to something else
# while the controller is still writing into it. No runtime test can observe a signature being wrong; the compiler is
# the only instrument that can, which is why this script exists and why its control matters.
#
# `--self-test` requires the *accepted* form to compile and the *refused* form to be refused. A check that cannot
# distinguish the two proves nothing.
set -u

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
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

bancada() {  # $1 = dir; $2 = file holding the body of main
    local dir="$1" corpo="$2"
    mkdir -p "${dir}/src"
    cat > "${dir}/Cargo.toml" <<EOF
[package]
name = "dma-soundness"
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
    { printf '#![no_std]\n#![no_main]\nuse cortex_m_rt::entry;\nuse efr32mg2x_hal::board::Board;\nuse efr32mg2x_hal::dma::PeripheralRequest;\nuse panic_halt as _;\n\n#[entry]\nfn main() -> ! {\n    let board = Board::take().unwrap();\n    let mut dma = board.dma().expect("the DMA controller is handed out once");\n    let mut ch0 = dma.channel0().expect("taken once");\n'; cat "${corpo}"; printf '    loop { cortex_m::asm::wfi(); }\n}\n'; } > "${dir}/src/main.rs"
    CARGO_TARGET_DIR="${TMPDIR}/dma-soundness-target" \
        cargo build --release --target "${TARGET}" --manifest-path "${dir}/Cargo.toml" \
        > "${dir}/build.log" 2>&1
}

RECUSADO='
    let mut buffer = [0u8; 16];
    let _ = ch0.start_peripheral_to_memory(0x2000_0000, &mut buffer, PeripheralRequest::None);
'

ACEITE='
    static mut BUFFER: [u8; 16] = [0u8; 16];
    // SAFETY: single-threaded, one reference, for the life of the program.
    let buffer: &'\''static mut [u8] = unsafe { &mut *core::ptr::addr_of_mut!(BUFFER) };
    let _ = ch0.start_peripheral_to_memory(0x2000_0000, buffer, PeripheralRequest::None);
'

if [ "${1:-}" = "--self-test" ]; then
    D="$(mktemp -d "${TMPDIR}/dma-self.XXXXXX")"
    printf '%s' "${ACEITE}" > "${D}/aceite.rs"
    if ! bancada "${D}/a" "${D}/aceite.rs"; then
        echo "  FAIL  the accepted form (a static buffer) did not compile -- the control is broken:"
        grep -E '^error' -A3 "${D}/a/build.log" | head -8
        exit 1
    fi
    printf '%s' "${RECUSADO}" > "${D}/recusado.rs"
    if bancada "${D}/r" "${D}/recusado.rs"; then
        echo "  FAIL  a stack buffer was accepted -- the soundness hole is open again"
        exit 1
    fi
    grep -qE "does not live long enough|may not live long enough|expects .*static" "${D}/r/build.log" \
        || { echo "  FAIL  the stack buffer was refused for the wrong reason:"; grep -E '^error' -A3 "${D}/r/build.log" | head -8; exit 1; }
    echo "  PASS  a static buffer compiles and a stack buffer is refused"
    exit 0
fi

D="$(mktemp -d "${TMPDIR}/dma.XXXXXX")"
printf '%s' "${RECUSADO}" > "${D}/recusado.rs"
if bancada "${D}/r" "${D}/recusado.rs"; then
    echo "FAIL  a stack buffer is accepted as a DMA destination -- safe code can make the controller write freed memory"
    exit 1
fi
# Refused for the *right* reason: "it did not compile" is not enough -- this file already passed once because the
# board had no `dma()` method at all, which is a different defect wearing the same verdict.
grep -qE "does not live long enough|may not live long enough|expects .*static" "${D}/r/build.log" \
    || { echo "FAIL  the stack buffer was refused for the wrong reason:"; grep -E '^error' -A3 "${D}/r/build.log" | head -8; exit 1; }
echo "PASS  DMA destinations must be static: a stack buffer is refused by the compiler"
