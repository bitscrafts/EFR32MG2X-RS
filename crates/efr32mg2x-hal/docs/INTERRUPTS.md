# The interrupt model

Three things stand between a peripheral event and your code, and a project that conflates them spends days on a
symptom it cannot see:

    the flag    IF      the peripheral latched an event
    the gate    IEN     the peripheral is allowed to ask for the vector
    the vector  NVIC    the core is allowed to run the handler

All three are needed. Arming the edge masks and unmasking the vector is not enough, because the per-pin gate is ahead of
both (measured 2026-11-27, `docs/04-reference/GPIO-INTERRUPT-2026-11-27.md`). Setting the gate and leaving the vector
masked produces a flag nobody reads. Unmasking a vector with a flag already set runs the handler before the application
has installed one, and the weak default handler is an infinite loop -- indistinguishable from a driver that hangs.

## What this crate arms, and what it leaves to you

| peripheral | the HAL writes | the HAL unmasks | you supply |
|---|---|---|---|
| GPIO edges (`extint`) | `GPIO.IEN` for the pin's bit, in `arm()` | yes, in `arm()`, for the parity vector | the handler for that parity, **before** calling `arm()` |
| I2C0 (async) | `I2C0.IEN` for the bits of the one wait | yes, in the `Future`'s first poll | `I2C0_IRQHandler` calling `i2c::on_interrupt()` |
| TIMERn overflow | `TIMERn.IEN.OF`, in `listen_overflow()` | no | nothing; poll the flag or unmask yourself |
| SYSRTC compare | `GRP0.IEN` for the compare channel | no | nothing, unless you use the blocking wait |
| LDMA channel done | `LDMA.IEN.CHDONE` for the channel | no | nothing; `dma::irq::flag()` and `gate()` read the state |
| EUSART errors | nothing (`IF` is read and cleared) | no | nothing |

The column that says "no" is deliberate: a driver that unmasked a vector the application never asked for would take
over a handler the application may already own.

## The four orderings, each paid for once

**Clear the flag before you arm the gate.** `i2c/async_impl.rs` writes the pending bits into the `_CLR` window and only
then sets the same bits in `IEN`:

    secure.if_().write(|w| w.bits(this.mask));          // one clears
    secure_en.ien().modify(|r, w| w.bits(r.bits() | this.mask));

An `IF` already set would make the interrupt fire immediately, the handler would disarm it, and the wait would return
`Ready` for an event that never happened.

**Disarm before you clear, in the handler.** `i2c::on_interrupt()` reads `IF`, then writes `IEN` to zero, then clears
`IF`. The order is the whole fix: the earlier version cleared first, so the condition stayed true and the handler
re-entered -- **44 647 591 handler entries became 6** over two transactions (measured 2026-11-27,
`docs/04-reference/ASYNC-I2C-INTERRUPT-2026-11-27.md`).

**Clear the pending flag before unmasking.** `Sysrtc` starts its compare at zero and the counter at zero, so the first
match is already pending; `sysrtc.rs` clears `GRP0.IF` and the comment says why: unmasking with a pending flag enters
the weak default handler before the caller has installed one.

**A handler must clear every flag of its parity, not only its own.** The GPIO vectors are split by pin parity, so two
channels share one handler. Clearing one flag leaves the other set, and the vector re-enters for ever.

## The window that decides whether a flag clears at all

Several blocks are write-one-to-clear in their own window and behave differently through the alias. The HAL reaches the
clear window through `crate::alias::clear_window`, and `eusart::clear_error_flags` returns the flags **before and
after** its write rather than asserting the result:

    let before = self.rx_flags();
    self.eusart.if_().write(|w| w.bits(ERROR_FLAGS));
    (before, self.rx_flags())

That is not caution for its own sake: the USART0 measurement of 2026-11-25 found that the same write through the secure
window did **not** clear its flags. Whether a given block clears is measured, and where it has not been measured the
API returns both readings so an instrument can say which happened.

## What is not established here

- No handler in this crate is `#[no_mangle]` except the I2C0 diagnostics, and those are `HAL_I2C0_`-prefixed. Your
  handlers are yours.
- Masked-vector behaviour under `cortex-m-rt`'s weak default is documented above from measurement on this part, not
  from a specification.
- The cost of an entry is not measured. The count of entries is, which is why the I2C0 fix is written as a count.
