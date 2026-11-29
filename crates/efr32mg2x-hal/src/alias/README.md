# alias

The peripheral alias windows: every Series 2 block is repeated at offsets of one, two and three thousand, and one of
them clears on read or write.

## What it is

`base + 0x1000` sets, `base + 0x2000` clears, `base + 0x3000` reads without touching the flag. A driver that wants to
clear a sticky bit uses the clear window and never a read-modify-write, because a read-modify-write of a `_CLR` or a
status word clears every other bit that was set while it was being computed.

## Why it is public

It was `pub(crate)` until 2026-11-28, when the microphone driver moved to the board BSP: the helper stayed here because
`wdog` and `i2c` use it, and the moved driver could no longer reach it. Exposing it adds no capability a consumer did not
already have -- the crate re-exports the whole PAC (`pub use efr32mg2x_pac as pac`), so raw register access is one line
away -- and duplicating the three lines into the other crate would have been the same window written twice.

## API at a glance

| item | kind | what it does |
|---|---|---|
| `clear_window` | unsafe fn | A view of the same block through its clear-on-write window. |

## Registers it touches

None of its own. It is the window, not a driver: `clear_window(base)` hands back the block's own type addressed at
`base + 0x2000`, so every write through it lands on the block's `_CLR` alias rather than the plain register. The blocks
that use it today are `wdog` and `i2c`, and the alias exists on every Series 2 peripheral -- `IF`, `IF_SET`, `IF_CLR` and
`IF_TGL` are one 0x1000-byte window apart in the vendor headers.

## What was measured

Nothing on the board. This module is arithmetic on an address and a type, and the crate's own host tests read it back:
the pointer offset is asserted, and the type it returns is the block type rather than a raw word. What a write through
the window does to a real flag is measured by the drivers that use it -- `wdog` and `i2c` -- not here.

## What is not proven

The `+0x3000` toggle window is documented by the module and used by no caller, so nothing in this crate exercises it.
The `+0x1000` set window is used by `sysrtc` for arming; that use is measured where it lives, not here.

## Using it

```rust
// The clear window of a block, then a write that clears only the bits named.
let clear = unsafe { alias::clear_window(i2c0) };
clear.if_().write(|w| w.bits(mask));
```
