//! board: the one place where the HAL touches the peripheral singletons, and the sequence the hardware demands.
//!
//! ## What it is
//!
//! `Board::take()` and the methods that belong to the board itself: `claim`, `core_peripherals`, `pac`, `sysclk_hz`,
//! `clock_hz`, `delay`, plus the free functions `i2c_static` and `gpio_static`. What the board hands out lives beside this
//! file, one page per theme -- `clocks`, `timers`, `peripherals`, `serial`, `spi`, `i2c`, `pins`.
//!
//! ## What it guarantees
//!
//! The gate goes on before a block is configured, because a missing `CMU_CLKEN0` bit is a precise bus fault on the first
//! register access and that failure belongs in one place rather than in every example. A peripheral is handed out once, and
//! `Handout` keeps "already given away" (`Taken`) apart from "it refused what it was asked" (`Driver`): one error would
//! make a caller read the first as the second.
//!
//! `core_peripherals` gives back what is left of `cortex_m::Peripherals`, so an application still reaches `NVIC`, `SCB` and
//! `SYST`. The field used to be `_cp` -- taken and never returned -- which meant a product could not reach them at all, and
//! could not take them itself either, because `Peripherals::take()` returns `None` once the board exists.
//!
//! ## What it does not do
//!
//! It does not enforce the hand-out beyond the slot table, and the slot table is a `Cell`: one program's bookkeeping, not
//! a lock, so it says nothing about a second core or an interrupt. It does not decide which pins a board uses -- that is
//! the BSP's -- and it does not reach EM3 or EM4. `take()` returns `None` the second time, which is what the PAC singleton
//! is for.
//!
//! ## The registers it touches
//!
//! `CMU_CLKEN0` and `CMU_CLKEN1` for the gates and `CMU`'s clock select for the sources; `MSC` for the flash controller's
//! unlock (`MSC_LOCKKEY_UNLOCK` = `0x1B71`, from `efr32mg24_msc.h:455` -- the first value tried here was remembered
//! rather than read and the register stayed locked, which is why the constant carries its source); the GPIO block for every
//! pin; and the block of each peripheral it hands out.

use efr32mg2x_pac as pac;

/// The MSC's unlock key: `MSC_LOCK_LOCKKEY_UNLOCK` = 0x1B71 in `efr32mg24_msc.h:455`.
///
/// The first value tried here was remembered rather than read, and the register stayed locked — which is why
/// this constant carries its source in the comment.
const MSC_LOCKKEY_UNLOCK: u16 = 0x1B71;

mod clocks;
mod i2c;
mod peripherals;
mod pins;
mod serial;
mod spi;
mod timers;

/// Everything an application needs from the XIAO MG24 Sense + Expansion Base.
pub struct Board {
    /// Held so `cortex_m::Peripherals::take()` cannot succeed a second time. SysTick stays inside it; `delay()`
    /// borrows it back and [`Board::core_peripherals`] hands what is left to the application.
    ///
    /// It was `_cp` -- taken and never given back -- which meant a product could not reach `NVIC`, `SCB` or `SYST` at
    /// all, and could not take them itself either: `Peripherals::take()` returns `None` once the board exists, so an
    /// example that took them first made `Board::take()` return `None` instead. Measured both ways in
    /// `examples/hal_dma_irq.rs`, which is where the review's finding 30 stopped being a theory.
    pub(in crate::board) cp: core::cell::RefCell<Option<cortex_m::Peripherals>>,
    pub(in crate::board) dp: pac::Peripherals,
    /// The SYSCLK in force, as far as this board has configured it.
    ///
    /// The board is the thing that changes the clock (`boost`), so it is the thing that knows it. Drivers take it
    /// from here instead of being handed a number at every call site: a caller repeating `DEFAULT_SYSCLK_HZ` is a
    /// caller that can repeat the wrong one, and a driver that assumed 19 MHz was already one defect too many.
    pub(in crate::board) sysclk_hz: core::cell::Cell<u32>,
    /// Which peripherals have been handed out. See [`Handout`] for what this can and cannot enforce.
    pub(in crate::board) slots: core::cell::Cell<crate::cores::slots::Slots>,
    pub(in crate::board) pins: core::cell::Cell<crate::cores::slots::Pins>,
}

/// Why a peripheral was not handed out.
///
/// Two different facts, kept apart on purpose: the board may have already given this peripheral away, or the
/// peripheral may be available and have refused its configuration. A single "error" would make a caller read the
/// first as the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handout<E> {
    /// The board already handed this peripheral out. One `steal()` per program is the rule; this is the refusal.
    Taken(crate::cores::slots::Taken),
    /// The peripheral was available and refused what it was asked to do.
    Driver(E),
}

impl Board {
    /// Take the peripherals and enable the bus clocks this HAL drives.
    ///
    /// Returns `None` if called twice, which is what the PAC singleton is for.
    pub fn take() -> Option<Self> {
        let dp = pac::Peripherals::take()?;
        // The core peripherals (SysTick, NVIC) are taken here for the same reason the PAC is:
        // so a caller never has to `steal()` one. `cortex_m::Peripherals::take()` returns `None`
        // the second time, exactly like the PAC's.
        let cp = cortex_m::Peripherals::take()?;
        // GPIO is needed by the I2C bit-banger and the LED; without this gate
        // the first DOUT/MODEL access faults (CFSR=0x8200, BFAR = the address).
        dp.cmu_s.clken0().modify(|_r, w| w.gpio().set_bit());
        Some(Self {
            dp,
            cp: core::cell::RefCell::new(Some(cp)),
            // Reset brings the part up on HFRCO at 19 MHz; `boost` is the only thing here that moves it.
            sysclk_hz: core::cell::Cell::new(crate::clock::DEFAULT_SYSCLK_HZ),
            slots: core::cell::Cell::new(crate::cores::slots::Slots::new()),
            pins: core::cell::Cell::new(crate::cores::slots::Pins::new()),
        })
    }

    /// Claim a peripheral for this program, or refuse because it is already out.
    ///
    /// Every hand-out below goes through here. The claim is a table of booleans rather than a move because the PAC's
    /// `steal()` hands back a zero-sized handle to a fixed address: two of them are indistinguishable to the compiler,
    /// so the only place the second one can be caught is here, at run time.
    fn claim(&self, slot: crate::cores::slots::Slot) -> Result<(), crate::cores::slots::Taken> {
        let mut table = self.slots.get();
        table.claim(slot)?;
        self.slots.set(table);
        Ok(())
    }

    /// Take the Cortex-M core peripherals: `SYST`, `NVIC`, `SCB`, `MPU`, `CPUID`, `DCB`, `DWT`, `ITM`, `FPU`.
    ///
    /// The board takes them so that nobody has to `steal()` one, and used to keep them for ever -- which left a product
    /// with no way at all to install an interrupt priority, program a deadline on SysTick, or read the fault registers.
    /// `delay()` borrows `SYST` back while a `Delay` exists, so take these after it is dropped, or keep to `NVIC` and
    /// `SCB` while it lives.
    ///
    /// `None` means they have already been taken from the board; there is one set.
    pub fn core_peripherals(&self) -> Option<cortex_m::Peripherals> {
        self.cp.borrow_mut().take()
    }

    /// The PAC view this board holds, as a reference.
    ///
    /// A driver that lives in a board BSP needs the peripheral it was written against, and the board is what owns the
    /// singleton. Handing out the reference keeps ownership where it is: the caller can configure a block, but cannot
    /// take the `Peripherals` struct itself, so the "taken twice" failure stays impossible.
    pub fn pac(&self) -> &pac::Peripherals {
        &self.dp
    }

    /// The system clock this board froze at boot, in hertz.
    ///
    /// A driver outside this crate that computes a divider needs the same number the board measured, not a guess: the
    /// buzzer's tone and the delay both scale with it.
    pub fn sysclk_hz(&self) -> u32 {
        self.sysclk_hz.get()
    }

    /// The frequency this board is running at.
    ///
    /// One place, because there were two: `pace_microphone` typed `19_000_000` into its period and
    /// `delay` used `DEFAULT_SYSCLK_HZ`, so a board that was boosted would have one of them right and
    /// the other wrong, silently. Callers that need a frequency -- `i2c0` wants one to divide down to
    /// a bus rate -- read it here instead of carrying their own copy.
    #[must_use]
    pub fn clock_hz(&self) -> crate::clock::Hertz {
        // It used to answer `DEFAULT_SYSCLK_HZ` regardless of what the board had done to the clock, which made
        // it a second, quieter source of the truth `apply_hfrco_cal` was already keeping. One accessor, and it
        // follows the boost.
        crate::clock::Hertz(self.sysclk_hz.get())
    }

    /// A millisecond delay on SysTick.
    ///
    /// The board owns the core peripherals, so no caller has to reach for
    /// `cortex_m::Peripherals::steal()` to get a delay — which is the same defect as stealing the
    /// PAC, one layer down.
    pub fn delay(&self) -> crate::delay::Delay {
        // SAFETY: the core peripherals were taken by `take()` and are held in `_cp`, so no caller reaches for
        // `Peripherals::steal()` -- every `Delay` here is the same SysTick, borrowed back, and nothing else in this
        // crate programs those registers.
        //
        // What that SAFETY note used to claim, and did not hold: "this is not a second owner". It was a second *handle*
        // over one counter, and every `delay_ms` reloaded SysTick and switched it off again, so two handles used in the
        // same interval reset each other's countdown and one of them returned early. (Outside review, 2026-11-27, f6.)
        //
        // **Closed 2026-11-28, option B.** `delay::configure_once` sets a free-running one-millisecond tick the first
        // time any `Delay` is built, and every wait afterwards only observes it: two handles can make each other wait
        // *longer* -- one may consume the wrap flag the other was waiting for -- and never shorter, which is the safe
        // direction. `Delay::free` still hands the counter back, now with the tick left configured instead of disabled.
        // The clock in force, not the one the part resets to. It was `DEFAULT_SYSCLK_HZ`, which made the delay
        // wrong by exactly the ratio of any boost or crystal change -- and silent, because a delay that returns
        // early looks the same as a delay that was right. Measured 2026-11-21 with the crystal running: five
        // `delay_ms(1000)` calls took 2,46 s of wall clock, and this is the line that explains the missing half.
        crate::delay::Delay::with_sysclk(
            // SAFETY: `Board` took `cortex_m::Peripherals` once at construction and keeps it; this borrows SysTick back
            // for the delay, and nothing else in this crate touches it.
            unsafe { cortex_m::Peripherals::steal() }.SYST,
            self.clock_hz().0,
        )
    }
}

/// A bit-banged bus that outlives the `Board` it came from.
///
/// A facade owns its buses for the life of the program, and a bus borrowed from a `Board` cannot
/// be stored in the same struct that owns the board. The registers live at a fixed address, so the
/// `'static` view is literally true; this function exists so a BSP never has to name the PAC to
/// get one.
#[must_use]
pub fn i2c_static(bus: crate::bus::Bus) -> crate::bus::BitBangI2c<'static> {
    crate::bus::BitBangI2c::on(gpio_static(), bus)
}

/// The GPIO register block as a `'static` reference.
///
/// MMIO lives at a fixed address for the whole life of the program, so `'static` is
/// literally true here. It exists because a facade (the BSP) needs to own bus
/// objects that outlive the `Board` value it took them from — the alternative is a
/// self-referential struct, which Rust does not allow, or passing the register block
/// through every call, which is worse.
///
/// The safety argument is the same one the PAC already makes for every register
/// access: the address is fixed by the silicon, and concurrent access is prevented
/// by the bus being owned by one place.
#[must_use]
pub(crate) fn gpio_static() -> &'static pac::gpio_s::RegisterBlock {
    // SAFETY: the GPIO block lives at a fixed address for the whole run, and the pointer comes from the PAC rather
    // than from a literal.
    //
    // The type is the **secure** GPIO block (`gpio_s`), and `0x5003_C000` is `GPIO_NS_BASE`
    // (`efr32mg24b220f1536im48.h:588` against `:537` for `GPIO_S_BASE`). With TrustZone off the two alias the
    // same registers, which is why this never showed up as a fault -- but a pointer whose address and type
    // name different blocks is a trap for whoever enables secure mode. Take the address from the PAC.
    unsafe { &*pac::GpioS::ptr() }
}
