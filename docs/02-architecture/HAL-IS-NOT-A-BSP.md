# The HAL is not a BSP

**Decided**: 2026-11-28, on the operator's correction: **«o hal nao é um BSP!!!»**  <!-- language-ok: English loanword, façade -->
**Status**: rule in force. The code does not obey it yet; this file says what that costs and how it is paid.

## The rule

`efr32mg2x-hal` is the driver for **this chip**. It may know a peripheral, a register, a clock tree and a claim. It may
not know a product: not a pad number a board chose, not a connector, not a default frequency a board wants, not a
peripheral a board happens to wire.

`xiao-mg24-bsp` is the board. It knows that PA8 is the console, that D10 is PA5, that the LED is PA7 and active low,
that PC9 is the odd analogue pin, and which defaults suit that board.

The dividing question for any line of code: **would it be wrong on a different board with the same chip?** If yes, it is
BSP, wherever it currently lives.

## What is measured today

`crates/efr32mg2x-hal/src/board/mod.rs` is **1647 lines** with **57 public methods**, and its own module documentation says:

> Everything an application needs from the XIAO MG24 Sense + Expansion Base.

and then names the pads:

> This is the board's **console** UART: on the XIAO MG24 the pads PA8 (TX) and PA9 (RX) are the ones …
> On the XIAO MG24 these are the pads the board itself documents as SPI — D10 = PA5 (MOSI) …
> This is one bus and not a per-pin table: it is what this board's odd analogue input (PC9) needs …

That is a BSP. It sits in the chip's HAL, it is the only way in, and the board crate that should own it
(`crates/xiao-mg24-bsp/src/module.rs`, 178 lines) is a thin facade over it.

## What that costs a product

1. **A stranger cannot use the chip without accepting this board.** The only entry point is `Board::take()`, which takes
   the PAC's `Peripherals` singleton. A product with its own board — or with an RTIC or Embassy app that wants the
   peripherals — has to either give the singleton up or not use the crate.
2. **Board facts are indistinguishable from chip facts.** A reader cannot tell which parts of the API are guaranteed by
   the silicon and which are somebody's wiring. `hal_no_board` does not exist, so nothing proves the chip half is
   usable on its own.
3. **The chip-level pieces that *should* be public are trapped inside the board:** the claim table (`cores::slots`),
   the clock gating, the `Handout` refusal type. They are useful to any product and are reachable only through
   `Board::…`.

## The split, and the order it is paid in

**Stays in `efr32mg2x-hal`** — chip, not board:

| piece | where it goes | why it is the chip's |
|---|---|---|
| `cores::slots` (claim table, `Slot`, `Pins`, `Taken`, `PinBusy`) | `src/cores/slots.rs`, already public | "this block is handed out once" is true of the silicon |
| the refusal type (`Handout<T>`) | a `handout` module, public | a driver refusing is the chip's behaviour |
| clock gating (`CMU` gates a peripheral before use) | `src/clock/`, as a documented step | a peripheral with no clock is a fact of this chip |
| driver constructors taking `(peripheral, config, &cmu)` | each module, as today | that is already the right shape |

**Moves to `xiao-mg24-bsp`** — board, not chip:

| piece | why |
|---|---|
| pad names: console PA8/PA9, D10=PA5, LED PA7 active low, PC9 analogue | a board chose them |
| `DEFAULT_SYSCLK_HZ`, the console baud, the bus rates the board's parts expect | a board chose them |
| the "everything enabled" façade (`module.rs`) | that is what a BSP is for |  <!-- language-ok: English loanword, façade -->
| `Board::take()` itself | a board handing out its own peripherals |

**Order of work**, so each step is measurable and none leaves a broken tree:

1. **DONE 2026-11-28** -- `examples/hal_no_board.rs` builds an IADC from `pac::Peripherals` with no `Board` in the file
   and records `noboard: ok=1 built=1 read=1 count=0 v=0` on the board. The gate has a guard that fails if that file
   ever grows a dependency on the board crate, so the proof cannot rot silently. GPIO is not in it yet: `Output::new`
   is `pub(crate)`, which is the finding step 2 has to fix.
2. `handout` and the clock-gating helper become public API, because step 1 needs them.
3. `xiao-mg24-bsp` grows the pad table and the façade, re-exporting the chip drivers underneath.  <!-- language-ok: English loanword, façade -->
4. `efr32mg2x-hal/src/board/mod.rs` is deleted **by moving**, not by rewriting: every method either becomes chip API (steps
   1–2) or lands in the BSP (step 3). Nothing is lost, because `mv` keeps it.

## How the rule is enforced, not just stated

- `grep -rn 'XIAO\|D10\|PA8\|PA9\|PC9' crates/efr32mg2x-hal/src/` must return nothing. It returns several lines today;
  the count is the debt.
- A gate step that fails on any of those tokens in the HAL — added with the first move, not before, because a check
  that fails on a tree nobody is changing teaches people to ignore the gate.
- **The first guard is in, for the narrow case**: the gate fails if `hal_no_board.rs` grows a reference to the board
  crate. The broad token check waits for the move.
- The example from step 1 is in the gate, so a future change cannot quietly make the chip half depend on the board
  again.

## What this document does not say

It does not say the board code is wrong — it is measured and it works. It says it is in the wrong crate, and that the
cost is paid by every reader who wants the chip without this board.
