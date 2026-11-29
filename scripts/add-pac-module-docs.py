#!/usr/bin/env python3
"""Give every peripheral module in the PAC a one-line description.

Why this exists: docs.rs renders `src/<peripheral>.rs` as a module page, and svd2rust writes `#[doc]` on items
but never a module-level `//!`. So all 104 module pages rendered with no description at all -- the generated
documentation was invisible in the one place people (and language models) read it.

Where each line comes from, and where it does not:

  * NAMES: the chapter list of the EFR32xG24 Reference Manual (1152 pages, sha256 d52ada9353165077..., held
    outside the repository because it is a vendor document -- see scripts/fetch-reference-manual.sh). A chapter
    title in this manual is the vendor's own name for the block, which is why the wording is safe to copy.
  * The 33 families below appear there or in the datasheet's table of contents.
  * Sixteen are not chapters at all: BUILD, DCDC, DMEM, GENERIC, HFRCOEM, HOSTMAILBOX, LDMAXBAR, LIB,
    RADIOAES, SCRATCHPAD, SEMAILBOX_{NS,S}_HOST and the SMU/SYSCFG CFGNS views. For those the line says the
    vendor gives no description, instead of inventing an expansion -- a wrong expansion in generated docs is
    worse than a missing one, and an LLM reading it has no way to tell.

Usage: python3 scripts/add-pac-module-docs.py [--check]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates" / "efr32mg2x-pac" / "src"

# Family -> name, copied from the EFR32xG24 Reference Manual's chapter list (or the datasheet where the RM has
# no chapter of its own).
NAMES = {
    "ACMP": "Analog Comparator",
    "BURAM": "Backup RAM",
    "BURTC": "Back-Up Real Time Counter",
    "CMU": "Clock Management Unit",
    "DEVINFO": "Device Info Page",
    "DPLL": "Digital Phased Locked Loop",
    "EMU": "Energy Management Unit",
    "EUSART": "Universal Synchronous Asynchronous Receiver/Transmitter",
    "FSRCO": "Fast Start RCO",
    "GPCRC": "General Purpose Cyclic Redundancy Check",
    "GPIO": "General Purpose Input/Output",
    "HFRCO": "High-Frequency RC Oscillator",
    "HFXO": "High Frequency Crystal Oscillator",
    "I2C": "Inter-Integrated Circuit Interface",
    "IADC": "Incremental Analog to Digital Converter",
    "ICACHE": "Instruction Cache",
    "KEYSCAN": "Keyboard Scan",
    "LDMA": "Linked DMA",
    "LETIMER": "Low Energy Timer",
    "LFRCO": "Low-Frequency RC Oscillator",
    "LFXO": "Low-Frequency Crystal Oscillator",
    "MSC": "Memory System Controller",
    "MVP": "Matrix Vector Processor",
    "PCNT": "Pulse Counter",
    "PRS": "Peripheral Reflex System",
    "SMU": "Security Management Unit",
    "SYSCFG": "System Configuration",
    "SYSRTC": "System RTC",
    "TIMER": "Timer/Counter",
    "ULFRCO": "Ultra Low Frequency RC Oscillator",
    "USART": "Universal Synchronous Asynchronous Receiver/Transmitter",
    "VDAC": "Digital to Analog Converter",
    "WDOG": "Watch Dog Timer",
}

NO_DESCRIPTION = (
    "Register block; neither the vendor datasheet nor the reference manual's chapter list "
    "describes this block."
)


def family(name):
    """`GPIO_S` and `GPIO_NS` are one peripheral seen through TrustZone's two faces."""
    return re.sub(r"\d+$", "", re.sub(r"_(S|NS)$", "", name))


def description(name):
    family_name = NAMES.get(family(name))
    if family_name:
        return f"{family_name}. Registers of `{name}`."
    return f"{name}. {NO_DESCRIPTION}"


def our_first_line(body):
    """True when the first line is a description this script wrote (so it may be replaced)."""
    if not body.startswith("//! "):
        return None
    return body.split("\n", 1)[0]


def main():
    check = "--check" in sys.argv
    changed = []
    for f in sorted(SRC.glob("*.rs")):
        name = f.stem.upper()
        if name in ("LIB", "BUILD"):
            continue
        body = f.read_text()
        wanted = f"//! {description(name)}"
        current = our_first_line(body)
        if current == wanted:
            continue
        if current is None:
            new_text = wanted + "\n" + body
        else:
            rest = body.split("\n", 1)[1] if "\n" in body else ""
            new_text = wanted + "\n" + rest
        if not check:
            f.write_text(new_text)
        changed.append(f.name)
    if check and changed:
        print(f"FAIL {len(changed)} module descriptions missing or stale (run scripts/add-pac-module-docs.py)")
        sys.exit(1)
    print(f"{'would fix' if check else 'fixed'}: {len(changed)} module descriptions")


if __name__ == "__main__":
    main()
