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
