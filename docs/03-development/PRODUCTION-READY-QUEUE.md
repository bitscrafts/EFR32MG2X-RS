# Production-ready queue, opened 2026-11-28

One row is one commit. A row closes only with the evidence named in `done when`, and the gate must be green on a clean
tree -- the two standing rules of this workspace: no commit on a red tree, and an instrument that cannot fail is not an
instrument.

The 34 findings behind the rows are in `PRODUCTION-READINESS-REVIEW-2026-11-28.md`, verbatim, with their `file:line`.
Rows whose review numbers are `--` come from the usability measurement in `USABILITY-BASELINE-2026-11-28.md` instead.

**Nothing here publishes anything.** The crate stays unpublished until this queue is empty and the operator says so.


## Group A -- a program hangs or corrupts memory (do these first)

### R1 -- CLOSED 892c32a

- review: 1
- closed by: 892c32a
- `Delay::new` delegated to the arming path; the constructor the crate's own doc teaches now starts the tick.
- done when: `delayclk` on the board: `d1=199995 e1=0`, two boots identical (measured 2026-11-28)

### R2 -- CLOSED 892c32a

- review: 4
- closed by: 892c32a
- `configure_for` re-arms when the declared clock differs. Before this the control read 200 ms, i.e. it could not fail.
- done when: `delayclk` control `x=400016 ex=0` -- a `Delay` told the core runs twice as fast must take twice as long

### R3 -- CLOSED faba352

- review: 23
- closed by: faba352
- The front page did not compile (5 unused imports, `let mut board`) and did not link (missing `critical-section-single-core`).
- done when: `bash scripts/check-readme-snippet.sh` in the gate, with a `--self-test` that refuses a snippet with an unused import

### R4 -- CLOSED 3c22ec4

- review: --
- closed by: 3c22ec4
- Wrong premise in `pin.rs`: `DOUT` has the `+0x1000`/`+0x2000` windows. `Pin::set` is now one store and ISR-callable.
- done when: `gpio-alias: dout=00000040 p=1 s=1 c=1 n=1 modeh=0000003c`, two boots (`pac_gpio_alias`)

### R5 -- CLOSED (this commit)

- review: 2, 3
- closed by: the commit that carries this line
- `free()` hands the counter back and anything may reprogram it afterwards; the arming check now asks the hardware instead of a static, and the sub-millisecond wait accumulates across a reload instead of jumping by the whole reload.
- done when: `delayclk` reads `g=19981 ge=0 loss=0 early=0` for a `Delay` built on a tick reprogrammed to reload 1, and for four waits forced to cross a reload; the control (same waits on the old loop) reads `loss=491 early=4` and FAILS. Two boots agree.

### R6 -- CLOSED (this commit)

- review: 5, 6
- closed by: the commit that carries this line
- `schedule_at` wrote the whole of `GRP0_IEN`, so arming a compare disarmed the overflow that counts wraps (36.4 h each); both arming paths now go through the write-1-to-set window at `+0x1000`. `now_wide` reads counter, wraps, counter, and retries if the counter went backwards -- so a wrap cannot land between the two halves of the number.
- done when: `sysrtcovf: ok=1 before=1 after=1 lost=0 seen=200 wraps=1 wakes=2` with a forced wrap inside the window. The control -- the whole-register store this replaces -- reads `ok=0 after=0 lost=1`.

### R7 -- CLOSED (this commit)

- review: 7
- closed by: the commit that carries this line
- The sync wait was bounded and then ignored: after 200 000 polls the function returned and the write went ahead into a register that had not finished synchronising. It returns a result now, every writing path propagates it, and `try_schedule_at` takes the budget as an argument so the refusal is reachable on a bench.
- done when: `sysrtcsync: ok=1 armed=1 window=1 refused=1 nowrite=1 accepted=1 wrote=1`, three runs: a zero budget is refused, the compare register still holds its previous value, and the same call with the normal budget writes. The instrument also caught a real bug in the fix -- `if spins == budget` never matched a zero budget, so a refusal of zero polls waited as long as any other.

### R8 -- CLOSED (this commit, waker; see note on 16)

- review: 15, 16
- closed by: the commit that carries this line
- `Until::poll` dropped `cx` on the floor and `on_interrupt` woke nothing; the example only worked because its ISR poked the executor's own flag and the loop re-polled after every `wfi`. `poll` now records the waker before arming the interrupt, and `on_interrupt` wakes it.
- done when: `i2c-async: who=0x6a pending=12 irq=12 wfi=12 wakes=12`, two runs, under an executor that sleeps until the *waker* says a poll is due. The control -- the driver without the waker -- hangs and leaves no record.
- open: finding 16 (the latched event is cleared before it is armed) is **not** closed here. The order in `poll` is still clear-then-arm, and the review rates it medium confidence because it depends on which waits are fed by latched `IF` bits. It needs its own instrument.

### R9 -- CLOSED (this commit)

- review: 9, 11
- closed by: the commit that carries this line
- `Transfer` and `Pending` held `&'a mut [T]` and stopped the channel in `Drop`. `core::mem::forget` is safe, it removes the `Drop`, and the borrow ends anyway -- so safe code could leave the controller writing into memory it had already handed to something else. Both now require `&'static mut [T]`: memory that lives for the whole program cannot be handed out twice. `Dma::channel0` returns `Option`, so the channel that programs the registers is handed out once.
- done when: `scripts/check-dma-soundness.sh` in the gate with `--self-test`: a `static` buffer compiles and a stack buffer is **refused for the right reason** (`does not live long enough`). Runtime unchanged, measured on the board after the change: `dmairq: ok=1 n=2047 am=2047 irq=1 sp=1 ...` and `dma-stop: armed=1 stA=1 busyA=0 stS=0 ctl=1`.


## Group B -- the API cannot do the job, or is unsound

### R10 -- CLOSED (this commit)

- review: 10
- closed by: the commit that carries this line
- `Board::dma()` hands the controller out, with its slot and its clock gate, and `examples/hal_dma_irq.rs` now runs entirely through the board instead of `Dma::take()` on the raw peripherals.
- done when: `dmairq: ok=1 n=2047 am=2047 irq=1 sp=1 tk=0 g=1 ad=1 af=0 cm=2047 cirq=0 csp=6 ctk=6 cg=0 cd=0 cf=1` -- the same numbers as before the change, with the copy, the gate and the control all intact.

### R11 -- CLOSED

- review: 8
- closed by: `b040e87` (see the note on attribution at the end of this file)
- The wait for HFRCOEM23 was bounded and its result thrown away, and the IADC clock was then pointed at it anyway -- which on this part faults on the first `CTRL` write (`0x49004008`). It returns a result now, and both hand-outs (`adc`, `converter`) propagate it; the two copies of that wait became one.
- done when: both paths still measure what they did (`adcgpio: ... up=4 off=0`, `«mic: dez leituras de um segundo»`, PASS). **Not proven**: the refusal is not drivable on this bench -- HFRCOEM23 comes up every time -- so the evidence is the type plus the bounded loop, written down rather than dressed up.

Finding 13 closed as **P1**: `microphone::Converter` no longer derives `Copy`, and `scripts/check-handles-are-unique.sh`
(in the gate) finds the shape rather than the name. See `PROBLEM-LIST-FOR-ANALYSIS.md` P1 for the control.

### R12 -- CLOSED (both halves, 2026-11-28: finding 14 was the FIFO read, finding 13 the `Copy` converter)

- review: 13, 14
- closed by: `b040e87`
- `read_on` read `SINGLEDATA`, which mirrors the head of the single-conversion FIFO without popping it: a second read returned the first conversion, for ever. It reads `SINGLEFIFODATA` now, which pops.
- done when: `adcfifo: ok=1 popped=1 again=1` -- the FIFO count is 0 after the read, twice. The control, the same instrument against `SINGLEDATA`, reads `popped=0 again=0`: the FIFO stays full and every read is the same conversion.
- **Open**: finding 13 (`Converter` is `Copy`, so a copy can skip the claim table) is a separate change and stays in this row until it is done.

The read-modify-write half closed as **P2**: `set_mode` and `EdgeWatch::bind` are inside one critical section each,
because the claim table makes the handles unique and not the port-wide register they share. Not measured -- nothing on
the bench interleaves two contexts there -- and the entry says so.

### R13 -- CLOSED (both halves, 2026-11-28: the `debug_assert` refusal, then the read-modify-write)

- review: 18, 20
- closed by: `b040e87`
- `EdgeWatch::bind` carried the `debug_assert!(pin < 16)` that `set_mode` had already been fixed for -- and in a
  release build a `debug_assert` does not exist, so `pin = 20` computed `1 << 20` and a four-bit field at `4 * 20` and
  rewrote the *next* channel's configuration. `pin::tests::pin_20_is_refused_instead_of_landing_on_pa12` covered
  `set_mode` and nothing else. The arithmetic is `channel_for(pin) -> Result<u8, PinError>` now, `bind` returns it,
  `Board::watch_edges`/`count_edges` propagate it, and the examples `.expect("the pin exists")` where a pin is a
  constant of the program.
- done when: `test pin::edge_tests::an_edge_channel_needs_a_pin_that_exists ... ok` (20 and 16 refused, 15 and 0
  accepted), plus both board paths still measuring: `gpioirq: n=8 ... cnt=8 off=0 dis=0` and
  `pcnt: ch=3 ... ok=25000 bad=50000`, both PASS.
- **Open** (review 18): `MODEH`, `MODEL`, `EXTIRISE`, `EXTIFALL` are still read-modify-write. A store to the alias
  windows sets or clears whole bits and a four-bit mode field cannot be written with one of them; what is left needs
  either a critical section around every mode write or the claim table R14 introduced extended to ports. Listed for
  the analysis run.

### R14 -- CLOSED

- closed by: `b040e87`

- review: 19
- Any number of `Pin` handles can drive one pin, from `Board` and from a free function that needs no `Board`.
- done when: Two handles for one pin cannot be created: the second returns `Err` or does not compile, proved by a host test and by a board run.

### R15 -- CLOSED for the HAL, and the premise refuted for PCNT

- review: 26
- closed by: the commit that carries this line
- Inventory first, and it is smaller than the review said: of the seventeen bounded waits in the HAL, fifteen already
  refused on the timeout path (`return false`, `return None`, `return Err`) -- most of them from earlier rows today.
  The two that broke and then wrote anyway were both in the PCNT: the `SYNCBUSY` handshake and the `EN.DISABLING` wait.
- The PCNT ones were then measured, and the measurement refutes the row. Making the timeout fatal stopped the example
  before it could record anything; the control -- the same instrument with the timeout counted and the write kept --
  gives `pcnt: ... status=PASS ... sync_to=14`. **The bit never clears inside the bound, in a run that works.** So the
  wait is not a gate that trips on a wedged block: it is 2 000 000 spins whose success condition is never met, and the
  write that follows is the one that does the job. It has been pretending to be a check.
- done when: `sync_timeouts()` is public and `hal_pcnt_gpio` records it every run (`sync_to=14`), so the claim stays
  measurable rather than remembered. Making it fatal was tried and rejected on the evidence above.
- **Open, and it is the real question**: which `SYNCBUSY` bits clear at all, how long they take, and what the writes
  are actually racing against. That is R25 below.

### R15b (was R15) -- what the wait should be

- The PCNT drives `EN`, `CTRL`, `CMD` and `TOP` behind a handshake whose busy bit does not clear within 2 000 000
  polls, yet the writes land. Either the predicate reads the wrong bit, or `SYNCBUSY` on this instance never falls
  because the block is clocked by something the driver did not start (the ULFRCO branch, `SYNCBUSY.CMD = 0x2`
  persistent -- the note in this file's blocked list).
- done when: an instrument reads `SYNCBUSY` either side of each of the four writes, for both clock branches, and says
  which bits fall and how long they took. Then the wait becomes a wait on something that happens.


## Group C -- reachability, ownership, wake-up

### R16 -- HALF CLOSED: one door into EM2, measured; the comparator's wake is still open

- review: 21, 22
- closed by: the commit that carries this line, for the second half only
- **Two doors, now one.** `Emu::enter_em2` wrote `SCR` through a raw pointer, set `1 << 2` by hand and cleared it
  afterwards; `Sleep::enter` did the same three steps through `set_sleepdeep`/`clear_sleepdeep`. `enter_em2` now
  configures only the EMU and delegates the sleep itself, so the `SLEEPDEEP` order and any future wake-source work
  live in one place.
- Measured with a new instrument, `examples/hal_em2_door.rs`, which drives **that** door (the one nobody measured
  before) and records through the mailbox rather than RTT:
  `em2door: ok=1 armed=1 entered=1 slept=1 before=479023088 after=479027090 em2=1` -- 4002 ticks for a 4000-tick
  interval, and `em2=1` is the EMU saying the part was in EM2.
- **And the control refuted the instrument, which is recorded rather than hidden.** With the compare disarmed the
  record still appears: `before=479764492 after=480245250 em2=1`, 480 758 ticks later. Something in this image wakes
  the part on its own -- most likely a `GRP0_IF` already pending when `unmask_interrupt` opens the vector. So `armed`
  is not evidence about the waker, and the example no longer counts it in its verdict; its doc says all of this.
- **Still open, the comparator half**: the ACMP has `IF`/`IEN` in the module doc but no method that arms a wake-up,
  and waking a part whose comparator input must change *while the core is asleep* needs an external stimulus this
  bench does not have. The plan is a pin and a jumper before claiming anything: a wake claimed without a measured
  crossing is exactly the class of claim this queue exists to avoid.

### R26 -- what wakes the part when nothing is armed

- Found by R16's control: `hal_em2_door` with the SYSRTC compare disarmed still woke after 480 758 ticks.
- The candidates in order: a `GRP0_IF` pending at `unmask_interrupt`; the SYSRTC's own overflow; the debugger surviving
  the sleep (`EM2DBGEN = 1` keeps the DAP alive and the DAP is an interrupt source); a wake from the LDMA or an
  `EXTINT` flag left set by whatever image ran before.
- done when: the same instrument reads `GRP0_IF` and `GRP0_IEN` either side of the sleep, and the run that wakes is
  the one whose flag was armed before it -- with a control where the flag is cleared first and the part stays asleep
  until reset.

### R17 -- CLOSED: one owner of the configuration, and the global path named for what it is

- review: 24
- closed by: the commit that carries this line
- There is one driver. What looked like a second is the **global path** -- `now_wide_global`, `schedule_at_global`,
  `acknowledge_compare_interrupt` -- which exists because an async time driver is a trait implementation and has
  nowhere to keep a handle. It was gated on `REGS_BASE != 0` (i.e. "somebody took the counter") in two of the three
  functions; `acknowledge_compare_interrupt` built a `Sysrtc0Ns::steal()` view with no gate at all, so a program that
  had never taken the counter could still clear its flags. It returns early now.
- The module documents the split instead of leaving it to be discovered: one owner of the configuration (the handle and
  the claim), and a read/schedule/acknowledge path for the executor that cannot configure anything else -- except the
  compare, which is why a program using both has to choose which one schedules deadlines.
- done when: `sysrtcsync: ok=1 armed=1 window=1 refused=1 nowrite=1 accepted=1 wrote=1 before=35648 after=35648 w1=1
  w2=1 polls=1` -- unchanged after the guard, so the path the time driver uses still works.

### R18 -- CLOSED: the library exported five bare names into every product

- review: 17
- closed by: the commit that carries this line
- The finding was in the crate, not in the examples: `src/i2c/async_impl.rs` declared five `#[no_mangle]` statics --
  `WAITS_TXBL`, `WAITS_TXC`, `LAST_STATUS`, `LAST_IF`, `LAST_WAIT` -- for SWD diagnostics. `#[no_mangle]` in a
  dependency puts the name in the **product's** namespace, in writable memory, so a product with its own `LAST_STATUS`
  gets a link error or, worse, two writers of one symbol with nothing to tell them apart.
- All five are prefixed `HAL_I2C0_` now, which keeps the `nm` handle the diagnostic exists for and takes the name out
  of everyone else's way. The rule is enforced, not remembered: `scripts/check-no-mangle-names.sh` (in the gate, with
  `--self-test`) refuses any `#[no_mangle]` item in the HAL that is not `HAL_`-prefixed.
- done when: `PASS  no-mangle: all 5 exported symbol(s) in the HAL carry the HAL_ prefix`, and the self-test refuses a
  bare `LAST_STATUS` -- which is the case that would otherwise read as a pass.
- **Not done, and named**: the counters are still compiled into every product. Putting them behind a `diagnostics`
  feature is the right next step and is a separate change; the collision, which is what breaks a product, is gone.

### R19 -- PARTLY CLOSED (this commit)

- review: 30
- closed by: the commit that carries this line, for the first half
- `Board` held `_cp` -- taken, never given back. Both orders were wrong: taking `cortex_m::Peripherals` before the board made `Board::take()` return `None`; taking it after made `Peripherals::take()` return `None`. Measured both ways in `examples/hal_dma_irq.rs`, which hung with no record at all.
- done when: `Board::core_peripherals()` hands them out (it exists since 2026-11-29 at `src/board/mod.rs:813`;
  what stays open is the RTIC half below, and it moves to the BSP with the rest of the board in R20) -- and `hal_dma_irq` takes `SYST` from it and passes. **Open**: with RTIC the PAC singleton is still burnt by `Board::take`, and there is no way to construct a board without a PAC singleton. That needs its own row.

### R21 -- OPEN

- review: 31
- 313 SAFETY notes exist and several are false -- presence is not soundness.
- done when: Every SAFETY note that says the register is one store is backed by a measurement or rewritten; a script lists notes claiming more than the code does.


## Group D -- the front page, the claims, the floor of usability

### R20 -- OPEN, and re-stated: the HAL is not a BSP

- review: 25
- corrected by the operator, 2026-11-28: **«o hal nao é um BSP!!!»**. The row is not "make a way to use the HAL without  <!-- language-ok: English loanword, façade -->
  the board" -- that framing treats the board as the crate's centre. The rule is that board knowledge does not belong in
  the chip crate at all. See `docs/02-architecture/HAL-IS-NOT-A-BSP.md` for the rule, the split and the order.
- **Measured debt**: `src/board/mod.rs` is 1647 lines with 57 public methods, its own doc says "Everything an application
  needs from the XIAO MG24 Sense + Expansion Base", and the HAL source names board pads 31 times (`XIAO`, `D10`, `PA8`,
  `PA9`, `PC9`), 7 of them in `board.rs` alone.
- **Order**, each step measurable and none leaving a broken tree:
  1. **DONE**: `hal_no_board` builds an IADC from `pac::Peripherals` with no `Board` in the file --
     `noboard: ok=1 built=1 read=1 count=0 v=0` -- and the gate refuses any reference to the board crate in that file.
     GPIO is not in it yet: `Output::new` is `pub(crate)`, which step 2 has to fix;
  2. **DONE 2026-11-28**: `pin::Output::new` and `pin::Input::with_pull_up` are public and take the **claim table** --
     `Output::new(gpio, &mut pins, port, pin, active_low) -> Result<_, PinBusy>` -- so there is no way to build a pin
     without owning it, with or without a board. `hal_no_board` now builds an IADC **and** claims a GPIO, and the second
     handle on one pad is refused: `noboard: ok=1 ... gpio=1 twice_refused=1`. The step also found the missing
     chip-level piece: `pin::enable_clock(&cmu)` opens the GPIO bus clock, which only `Board::take` had been doing --
     without it the first mode write faults, which is what the first run of the extended example did;
  3. `xiao-mg24-bsp` grows the pad table and the façade, re-exporting the chip drivers underneath;  <!-- language-ok: English loanword, façade -->
  4. `hal/src/board/mod.rs` is deleted **by moving** -- every method either becomes chip API or lands in the BSP.
- **Measured 2026-11-29, before the move** (this is the split steps 3 and 4 execute): `board.rs` holds **59** `pub fn`,
  and counting by what each body touches is the wrong test -- `route_i2c0`, `spi0_on(port, pin, ..)` and `boost_to_56_mhz`
  touch only chip registers while being board decisions. The test that holds is *does the function choose a pad or a
  board clock*:

      board (to the BSP)   every `route_*`, every `*_on(port, pin, ..)`, `boost_to_38/56/80_mhz`, `sysclk_hz`,
                           `timer0_counter`, `timer0_free_running`, `timer0_free_running_prescaled`, `delay`,
                           `sleep`, `allocate_odd_cd_bus`, `iadc0_for_microphone`, `i2c_static`
      chip (stays, in the driver module)   `take`, `pac`, `core_peripherals`, `i2c0`, `i2c1`, `usart0`, `timer1..4`,
                           and the bare `spi_on`/`timer*` hand-outs once the pin arguments are gone
      deleted outright     nothing: every one of the 59 is either a pad choice or a handle
- done when: `grep -rn 'XIAO\|D10\|PA8\|PA9\|PC9' crates/efr32mg2x-hal/src/` returns nothing, `hal_no_board` is in
  the gate, and the BSP still measures what it measures today.

### R22 -- OPEN

- review: 29, 12
- The `proven`/`absent` tables miss what a product reader needs, and `CLAUDE.md` claims a microphone stream the driver does not implement.
- done when: The README's tables state, per module, what is measured on the board and what is not; the LDMA/microphone claim is removed or made true.

### R23 -- CLOSED 2026-11-29: the `mg24` feature is real, and the second `device.x` is gone

- review: 27, 28
- **First half, closed by the commit that carries this line.** The HAL depended on the PAC without
  `default-features = false`, so `default = []` changed nothing: the PAC's own default pulled the device in regardless.
  Measured before the change: `cargo build --no-default-features` returned **rc 0**, i.e. the crate handed out a
  register map the caller had asked not to have. After: `mg24` on builds (rc 0); `mg24` off fails **inside the PAC, with
  the PAC's own message** -- `error: enable a device feature: mg24 (EFR32MG24B220F1536IM48)` -- which is the refusal the
  manifest had been claiming all along.
  - The same measurement found what the dependency was hiding: the PAC's `Peripherals::take()` is generated **only** with
    the PAC's `critical-section` feature, and without it `take()` returns the struct instead of an `Option`, so
    `board.rs:61` and `dma/mod.rs:161` stop compiling (E0599). `mg24` now forwards that feature. It is the PAC's
    singleton guard, not a provider: who implements critical sections is still the application's decision.
- **Second half, closed by the same commit.** `crates/efr32mg2x-hal/device.x` was **byte-identical** to the PAC's
  (`diff -q` reports nothing), and the HAL's `build.rs` copied it into `OUT_DIR` and added that directory to the link
  search path -- so the same weak vector table reached the link twice, and a divergent edit to either copy would have been
  resolved by whichever directory the linker searched first. It is the `memory.x` defect again, one directory over: this
  crate's own `build.rs` already records that one, where two layouts (1472K and 1512K) meant the NVM3 reservation was
  silently ignored in every image. The copy is gone, the file moved to `_trash/` rather than deleted, and
  `docs/LINKER_SETUP.md` now says the PAC owns the vector table. Measured: `cargo build -p efr32mg2x-hal --examples` with
  the target `thumbv8m.main-none-eabihf` returns rc 0, i.e. the images still link off the PAC's copy.
- done when: `mg24` off still builds, or the manifest says why it cannot (done: it cannot, and the PAC says so); and the
  HAL does not carry a second `device.x`.

### R24 -- CLOSED for `Display`, 2026-11-28 (the wording is a follow-up)

- review: --
- My own measurement: 14 of 17 error types could not be printed, so a product could not log why a call failed.
- What closed it: `Display` for every error type in the crate, enforced by a test that fails to compile if one is
  removed (`error_display_tests::every_error_type_can_be_printed`, 21 public paths), and a second test that the text is
  the driver's own words rather than an empty string. On the board:
  `errors: ok=1 printed=4 len=74 control_empty=1 text=I2C NACK received;SPI overrun error;adc: timeout;Invalid duty cycle value;`
  -- and the control (`control_empty=1`) is what proves the text came from `Display` and not from the buffer.
- `defmt::Format` is derived for the same types behind a new `defmt` feature, which is what makes the removal that
  started this row impossible to repeat silently: the note in `timer/types.rs` said an implementation had been removed
  "to avoid feature flag warnings", and nothing failed, so nobody knew. It is a feature now, not a deletion.
- **Open half**: 17 of the 21 messages were generated from their variant names, so they read as `adc: timeout` while the
  hand-written ones read as `I2C NACK received`. They are true and they name the reason; they are not yet all in one
  voice, and that is a wording pass, not a correctness one.

## Note on attribution

Rows R11 and R12 and R13 each had their own commit prepared, and each was **refused by the gate** -- not for the row,
for the tree: the gate ran while the next row's edit was already in the working tree, so it compiled a HAL with a
half-applied change. R11's commit was refused because `adc/mod.rs` had just been given `fifodata`, a method the PAC
does not have under that name; R12's because the module README had no row for `fifo_count` yet; R13's because two
README rows and the README snippet's new `.expect` were still missing. The fixes landed, the tree went green, and all
four rows went in together as `b040e87`.

The lesson is in the order of the two operations, not in the rows: **a background commit is a read of the tree, and
editing the tree while it runs means the gate tests something nobody is proposing to commit.** The rows are closed
and the code is measured; the history is one commit where it could have been four, and saying so is cheaper than a
history that pretends otherwise.

## Group E -- after the HAL is published: Bluetooth

Ordered by the operator on 2026-11-29: **«apos a publicação do HAL o proximo sera o ble»**. None of these blocks the HAL,  <!-- language-ok: English loanword, façade -->
and none of them belongs in the HAL: the radio is not the MCU.

### E1 -- OPEN: the antenna path and the transmit power are never selected

- measured 2026-11-29: `RAIL_SetAntennaPath` 0 occurrences, `RAIL_ConfigAntenna` 0, `RAIL_SetTxPower*` 0 in the BLE stack;
  the one `RAIL_GetRfPath` in the tree only *reads*. The radio runs on the library's default and nobody has asked what
  it is. Detail, the four mailbox words that already report it, and the five steps that close it:
  `docs/04-reference/BLE-ANTENNA-2026-11-29.md`.
- done when: one boot reports the default path and level, the path the PCB wants is chosen with the schematic as the
  source, and two boots at the far end of the bench differ measurably with the path set.

### E2 -- OPEN: D2f pairing (the security manager fails before the key exchange)

### E3 -- OPEN: D2g, the BME680 gas resistance

### E4 -- OPEN: Zigbee (D3), then Thread/Matter (D4)

## Group F -- standardisation, raised by the operator on 2026-11-29

Ordered words: **«EXIJO standardização! não pode crescer desse jeito! longe de uma abordagem profissional»**, and then  <!-- language-ok: English loanword, façade -->
**«estou alertando situações que tem de ir para a fila!»**. The rows below exist so that no finding of this week lives  <!-- language-ok: English loanword, façade -->
only in a conversation.

### F1 -- CLOSED 2026-11-29: one module, one directory, and the rule written down

- measured before: 17 modules were directories and 14 were a single `src/<module>.rs` beside a `<module>/` folder that
  held nothing but a README. On a file browser the folder reads as an empty module -- the question *"where are the
  sources related to `efr32mg2x-hal/src/pin`"* has that cause and no other.
- done: the 14 moved by `git mv src/<module>.rs src/<module>/mod.rs`, `crate::<module>` unchanged, build rc 0;
  `src/README.md` states the rule (`mod.rs`, `types.rs` at four public types, `traits.rs` when a trait is declared,
  `README.md` always); `pin` split -- `mod.rs` 521 lines, `types.rs` 84, `use crate::pac;`, nine fields `pub(crate)`.
- the first attempt failed and was reverted from `HEAD`: the block scanner wrote a 15-line `types.rs` and left the structs
  in no file. A split that does not build is not a step.

### F2 -- CLOSED 2026-11-29: one shape for a module page, enforced

- measured before: the six sections already existed in 30 or 31 of the 31 module READMEs -- the standard was in the
  content; what was missing was the form. Fourteen files used `#` for their section headings, so the same page rendered as
  six top-level titles in one module and six second-level in the next; `alias` was missing four of the six sections.
- done: `scripts/templates/readme-module.tmpl` (the six required sections plus the optional ones a richer module wants),
  `scripts/check-module-readme.py` in the gate with `--self-test` that refuses a second title, a reordered section and a
  missing one; the thirteen heading levels demoted, `alias` given its four sections with facts.
- measured after: `PASS  every module README follows the template (31 module(s))`.

### F3 -- CLOSED 2026-11-29: the two modules the rule named now have their own files

- measured before: `bus` was recorded here as carrying four public types and declaring `I2cBus`; `dma` declares
  `TransferElement`. The count was wrong for `bus`: it holds three public types, so the rule gave it `traits.rs` and not
  `types.rs`.
- done: `bus/traits.rs` holds `I2cBus` and `use super::BusError;`, `mod.rs` 137 -> 108 lines; `dma/traits.rs` holds
  `TransferElement` with the six integer implementations and `use super::types::TransferSize;`, `dma/mod.rs` re-exports
  both; `cargo build -p efr32mg2x-hal --target thumbv8m.main-none-eabihf` rc 0 after each move.
- the measurement that corrected the row is kept in `src/README.md`: a rule that is satisfied by moving code around is
  worth less than one that is allowed to say the guess was wrong.

- measured 2026-11-29: `bus` carries four public types and declares `i2c::I2cBus`; `dma` declares `TransferElement`.
  Both cross the rule in `src/README.md` and neither has been moved yet. They are named here rather than exempted.
- done when: each has its `types.rs` / `traits.rs`, the build is green, and the rule's check reports nothing outstanding.

### F4 -- OPEN: 44 of the 52 HAL examples are board programs, not HAL examples

- operator's words, twice: **«os exemplos que vi têm esse padrão»** and **«quero exemplos de HAL e não de BSP na HAL,  <!-- language-ok: English loanword, façade -->
  isso quebra o princípio»**. A HAL example shows one peripheral -- the peripheral from `pac::Peripherals`, the pin passed  <!-- language-ok: English loanword, façade -->
  in -- and names no board. `board::led` and `Board::new` are the BSP's vocabulary.
- measured 2026-11-29: 44 of 52 examples call `Board`; the six that do not (`hal_dma_link`, `hal_dma_stop`,
  `hal_errors_print`, `hal_fault_record`, `hal_no_board`, `hal_rtt_hello`) are the shape the rest must take.
- instrument, in the tree today: `scripts/check-hal-layering.sh` with `--self-test`, and the debt as a shrink-only list,
  `scripts/hal-layering-allowlist.txt` -- `PASS  no board code outside the allowlist; 44 of 52 example(s) still to move`.
- the move, per example, and nothing is deleted: the board program goes to `crates/xiao-mg24-bsp/examples/`, the module
  keeps a HAL-shaped example in its place, and the allowlist line leaves in the same commit. Start with the modules that
  hold the most: `i2c`, `spi`, `usart`, `timer`.
- done when: the allowlist is empty, `Board` exists only in the BSP, and every HAL module still has an example.

### F5 -- OPEN: the file ceiling, so it cannot grow back this way

- measured 2026-11-29: `board/mod.rs` 1636 lines, `sysrtc/mod.rs` 784, `dma/mod.rs` 736, `pin/mod.rs` 521.
- the rule to adopt: no file over 400 lines; a file that crosses it splits by responsibility, not by line count -- which
  is what `pin` just did, and what `board` cannot do inside the HAL at all (it belongs to the BSP).
- done when: `scripts/check-file-size.py` (with `--self-test`) is in the gate, the violations are a shrink-only list, and
  the list is empty.

### F6 -- OPEN: a word list is a sample of a language, so the accented character is the second signal

- the operator, twice: **«temos de correr todo o repositório à procura de código e documentação em português»**. The check
  that answers it exists and reads every tracked prose file, but it reads a list of 149 Portuguese words, and the lesson
  already recorded in this tree is that a list is a sample: 71 Portuguese lines survived while that check reported zero.
- measured 2026-11-29, whole repository, `«...»` and `language-ok:` stripped: **6 lines** carry an accented character, and
  none of them is forgotten Portuguese -- `façade` on four lines (an English loanword), one quotation of the operator in
  `SYSRTC-FOR-THREE-PROTOCOLS.md`, and the marker list inside `check-language.sh` itself. Each of the six now carries
  `language-ok:` with its reason on its own line.
- the instrument to add: a second detector in `check-language.sh` for `[ãõçáéíóúâêôà]`, which English almost never uses,
  counted as its own family so the two signals are never confused. It is deliberately not in there yet: the script strips
  guillemets, honours `language-ok:` and counts families separately, and editing it without budget to verify it is how a
  gate goes red for the wrong reason.
- done when: the accent pass runs in the gate with a near-miss control (a line with `façade` and a `language-ok:` marker
  must pass; the same line without the marker must fail), and the whole repository reports zero unmarked accents.

## Group G -- the book, ordered by the operator on 2026-11-29 while the HAL is being finished

Words: **«temos também muito trabalho para ser feito no livro, estamos aprontando o HAL e as duas partes iniciais já
podem avançar bastante»**. The book is behind the code, and the gap is measurable rather than a matter of taste.

### G1 -- OPEN: the book's missing chapters are the HAL modules that already exist and are already measured

- measured 2026-11-29: 65 `.tex` files exist, and `main.tex` still declares 13 chapters whose body is the line
  `\section*{This chapter content will be added}` -- 8 of them:

      Phase B: Communication Peripherals - USART        Phase D: Wireless Protocol Stacks - RAIL Foundation
      Phase B: SPI Master Mode (Three Variants)         Phase D3: Zigbee 3.0
      Phase C: Advanced Peripherals - DMA, ADC, Power   Phase D4: Thread and Matter
      Production Deployment and Ecosystem Integration   Complete Project Walkthrough

- four of those four first ones map onto modules that are written and measured in the tree today: `eusart` 350 lines,
  `spi` 577, `dma` 736, `adc` 455, plus the power side in `emu` 495. The material for those chapters is not research; it is
  the module pages, the examples and the measurement tables that already exist.
- Parts I and II do not depend on any open HAL work: PAC generation, the build, GPIO, clocks and the bootloader are
  finished and measured, so those chapters can advance now, in parallel with the HAL queue.
- done when: each of the four communication/peripheral chapters exists as a real chapter (not a one-line body), its
  printed code is drawn from `examples/` that the gate compiles, and `check-tex.py` stays at 0 defects.

### G2 -- OPEN: the PDF cannot be rebuilt inside this container, so the compile belongs to lnx

- measured 2026-11-29: `bash docs/06-book/build.sh --container` stops with
  `no local XeLaTeX and no podman/docker: install texlive-xetex or a container engine`. The Hermes container has neither.
- consequence: the PDF at the repository root is the only artefact a reader gets, and it is stale until the build runs on
  lnx, where the texlive image exists. Every chapter added without that step widens the gap between the book and its PDF.
- done when: the build runs on lnx from the dispatch script (not from an ad-hoc ssh command), and the page count in the
  report comes from `pdfinfo` on the produced file rather than from the build log.

### G3 -- CLOSED 2026-11-29: chapter 16 existed only as a placeholder, and it is the chapter this week wrote

- `main.tex` carried `\chapter{Documentation Strategies and Project Management}` followed by
  `\section*{This chapter content will be added}` -- the one chapter whose material the week had already produced.
- done: the chapter now argues that a standard is whatever the build refuses to accept, organised by the three artefacts
  (code, page, means) and closing on the three failures with the numbers that produced them. `check-tex.py` 0 defects at
  67 files, `check-refs.py` VERDICT PASS.
- found on the way: `check-refs.py` resolved the repository root as `docs/` instead of the repository, and reported seven
  files missing that all seven exist -- `scripts/flash.sh` and `scripts/gate.sh` among them. One line, and without it the
  book could not be rebuilt by anyone.

### G4 -- OPEN: the book states what the implementation does, and almost never why against esp-hal, nrf-hal or embassy

- the operator, 2026-11-29: **«no livro não vejo muito as opções tomadas na implementação, por exemplo em comparação a
  implementações existentes tipo esp32, nrf32 entre outras»**. Correct, and it is the gap that matters most: a reader who
  cannot see the alternatives cannot judge a decision, only accept it.
- the decisions that need this treatment, each one already traceable to code in this tree:

      ownership of peripherals      `Peripherals::take()` and the critical-section guard      vs embassy-nrf's `split()`
      ownership of a pin            the claim table in `pin` and `Output::new` returning Result vs esp-hal's `AnyPin`,
                                                                                              nrf-hal's typed pins
      register access               svd2rust PAC with `_SET`/`_CLR`/`_TGL` windows              vs the write-with-mask
                                                                                              style of stm32-rs
      the async model               interrupt-driven futures, one `Waker` per peripheral      vs embassy's executor and
                                                                                              time driver
      clock ownership               `FrozenClocks` held by the driver that needs a frequency  vs a global singleton
      error surface                 `Display` + `defmt` behind a feature, one error type per module
      the radio                     RAIL behind a -sys crate, outside the HAL                 vs esp-hal's `esp-wifi`

- the method is fixed, because this is where a book becomes fiction: **every claim about another implementation is quoted
  from its source, at a pinned version, with the file and the line**, in the same style as a measurement table. A claim
  about `esp-hal` written from memory is not a comparison; it is a guess with a URL.
- done when: each decision above has a paragraph naming the alternative, quoting it, and stating the cost of the choice in
  this crate -- including the ones where the sibling implementation is better.

### G5 -- OPEN: the book has to become the porting manual for a new platform, processor or vendor

- the operator, 2026-11-29: **«esse livro é um trabalho sério para quem no futuro queira dar suporte a uma
  plataforma/processador/marca nova -- tipo livro de receitas para uma abordagem tranquila e padronizada»**. That is a
  different book from the one on disk: what is written today narrates this crate; what is asked for is the method a
  stranger can apply to silicon nobody here has touched.
- the structure it needs, and each step is one this repository has actually executed at least once:

      1. gather the truth        SVD or vendor pack, reference manual, datasheet, errata sheet. The erratum is a chapter
                                 in its own right: it is where the manual is wrong and the silicon is not.
      2. generate the PAC        svd2rust, then read the generated register names against the manual, by hand, once.
      3. the memory map          memory.x, device.x, the vector table, and the bootloader's idea of where flash starts.
                                 One owner of the layout: the vector table is published by one crate, never copied.
      4. the clock tree first    nothing works before the clocks, and a clock chosen wrongly produces no error, only
                                 silence. Measure it with a counter before trusting it.
      5. one proof              a pin, a delay, an oscilloscope or a counter. A board that blinks is a board whose toolchain,
                                 memory map, vector table and clock all agree.
      6. the standard shape      mod.rs / types.rs / traits.rs / README.md, a measurement table, and a list of what is not
                                 verified. The shape is the same on every vendor; only the registers differ.
      7. layer discipline        the HAL speaks of the peripheral, the BSP speaks of the board, and the HAL names no pad.
      8. examples as contract    one HAL example per module, compiled by the gate; a board program belongs to the BSP.
      9. the gate                fmt, clippy, docs with warnings denied, the no-std target, docs build, and checks with
                                 self-tests -- one per rule, each able to fail, and each debt list shrinking.
     10. publish                only when the readiness queue is empty, because a published crate is a promise.

- the part that only this repository can write is the traps, each one already recorded: an interrupt flag that fires
  before it is armed; a peripheral whose SYNCBUSY must never be polled because the read never returns and the bus stalls;
  a `device.x` copied into a second crate on the same link path; a device feature that changes nothing because the
  dependency's own default pulls the device in; a clock window that needs `_SET` where `_CLR` was written.
- done when: the book carries this part as a sequence a stranger can follow without this repository in front of them, and
  every trap in it cites the chapter where the measurement lives.

### G6 -- CLOSED 2026-11-29: the two decisions that let this work without the board are documented with their measure

- the operator: **«isso a utilização do gate! dos *-cores para poder-se trabalhar sem o hardware! são boas decisões que
  têm de ficar documentadas»**. Chapter 14 argued the policy split and chapter 3 described the gate, but neither carried
  the numbers, so neither decision could be judged by a reader.
- measured 2026-11-29: 19 `libraries/*-core` crates, 96 host tests across 10 of them, none published, each included into
  the hardware crate by `#[path]` so the tested bytes and the firmware bytes are one file; 49 pass points and 25
  `check-*` scripts in the gate, four of which exist because an earlier check was wrong.
- done: section `10.08-the-board-you-do-not-need` in chapter 14, wired in `main`'s chapter input list, with the numbers,
  the `#[path]` rule, and the shrink-only debt list described as the shape a rule takes when it cannot be met yet.

### G7 -- OPEN: the means have outgrown shell, and the options are documented with their costs

- the operator, 2026-11-29: **«xtask e outras opções»**. The question is what the gate and its checks should be written
  in, and it deserves numbers rather than taste.
- measured: `scripts/` 116 files (73 shell, 39 Python); 26 `check-*` scripts totalling 2 595 lines, largest
  `check-missing-docs.py` at 293; `gate.sh` 861 lines; no `xtask` in the tree.
- the options, with their cost, are now written into the book (chapter 16, "Where the means live: xtask, and the
  alternatives that were measured first"): shell (zero dependencies, no types, quoting is where a real defect came from),
  xtask (typed and testable, but compiled and no longer readable in a browser), just (dispatch, not logic), make
  (timestamps are not what a check wants), Python-only (readable, drops the shell quoting class, needs a runtime).
- the decision recorded: the gate stays shell because it is dispatch, the checks stay Python because they are logic, and
  xtask is the destination when a check needs to share typed code with the crate it inspects -- true today for the
  PAC-derived naming family alone.
- done when: either `cargo xtask` exists with one subcommand per check and the shell gate is reduced to calling it, or a
  review records why the current split is kept after another six months of growth.

### G8 -- OPEN: every practice in this repository becomes a written, checkable rule -- for a human and for an LLM

- the operator, 2026-11-29: **«todas as best practices têm de ser implementadas e detalhadas no livro para servir de
  exemplo ao futuro implementador! inclusive se for um LLM»**. Three requirements follow from the words, and they are the
  test of the chapter: a practice must live in a file that loads without being asked for, it must be checkable by a
  machine, and its check must have been seen to fail.
- the inventory measured today, which is what the chapter has to describe rather than invent:

      agent files        AGENTS.md and CLAUDE.md at the repository root, and the workspace files above them: the rules
                         an agent reads before touching anything, including the one that says never to act for the
                         operator and never to use his accounts
      the gate           861 lines of shell, 50 pass points, 26 `check-*` scripts
      the templates      `readme-module.tmpl` and the crate page templates: the shape a new artefact takes
      the queue          one row per finding, each naming the instrument that closes it and the words that raised it
      the language rule  a marker budget of zero, an exemption marker on the line it exempts, and a quotation kept in the
                         words it was said in
      the debt lists     `hal-layering-allowlist.txt` and its siblings: a rule that cannot be met yet, measured, refused
                         when it grows
      the dispatch rule  every delegation runs from a script, with the session id written to a file
      the resume rule    a register of unfinished work with the exact command to continue it
      hooks              agent-memory-gate.sh , agent-memory-ledger.sh , agent-memory-pre.sh , agent-memory-restart.sh , agent-memory-write.sh , laya-ask-nudge.sh , laya-gate.sh , nudge-selftest.sh , operator-account-guard.sh , pii-memory-write.sh , pii-queue-context.sh
- what the chapter must state, because an LLM implementer will otherwise optimise for passing and not for the property:
  a rule that lives only in prose does not load; a rule without a check is a wish; a check without a control is
  unverified; and a check that passes while the live path is broken certifies the defect. Each of those four sentences is
  already backed by a specific failure in this tree, and the chapter cites the failure rather than the principle.
- done when: each practice above has a book section with (a) the rule, (b) the file it lives in, (c) the command that
  verifies it, (d) the near-miss case that must still pass, and (e) the defect in this repository that produced it.

### F7 -- OPEN: a trait is declared only when a second implementation exists, and `embedded-hal` coverage is the real gap

- the operator, 2026-11-29: **«mas os módulos não têm de declarar traits públicos?»** The measurement answers it and then
  points somewhere else.
- measured: 2 of 31 modules declare a public trait of their own -- `bus` (`I2cBus`, and the second implementation is real
  today: the GPIO bit-banger works while the on-chip I2C0 does not complete a read) and `dma` (`TransferElement`, over the
  three transfer sizes). 4 modules implement standard `embedded-hal` traits: `usart` 4 implementations, `spi` 6, `i2c` 4,
  `dma` 6. Five modules carry a `traits.rs` that declares no public trait at all -- `adc`, `emu`, `rtc`, `timer`, `wdog`, 9
  to 23 lines each -- which is a file that exists and says little, the opposite of the rule.
- the finding: a trait with one implementor is ceremony, so the small number is right. The gap is the other direction --
  `pin` implements no `embedded_hal::digital::{InputPin, OutputPin}`, `delay` implements no `DelayNs`, and `adc`/`pwm`
  implement none of their standard traits. A crate whose thesis is that the pattern transfers to another vendor has to be
  usable by the ecosystem's drivers without an adapter.
- done when: `pin`, `delay`, `adc` and `pwm` implement the standard traits where the peripheral fits, the five `traits.rs`
  files that declare nothing are either given a declaration they need or removed, and the counts above are re-measured in
  this row.

