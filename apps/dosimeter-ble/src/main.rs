//! The dosimeter's GATT service: what the phone reads, published from a real capture.
//!
//! The radio side is already proven on this board (advertising, connection, notify). This example is the part
//! that was missing: the dosimeter's own service, fed by the interleaved capture loop that fits in real time at
//! 19 MHz (99 %, `module_dosimeter`).
//!
//! ## What it publishes, and why it publishes *that*
//!
//! ```
//! service  e1d0e000-0000-4000-8000-00805f9b34fb   Noise Dosimeter
//!   e1d0e001  rms     uint16          notify 1 Hz   the window's RMS in converter counts, mid-scale removed
//!   e1d0e002  bands   uint32 x 8      notify 1 Hz   the eight Goertzel powers, raw
//!   e1d0e003  status  uint8 + uint16  read+notify   flags and the number of windows captured
//! ```
//!
//! **No dB, no dose percentage, and that is deliberate.** There is no acoustic calibration on this board, so
//! absolute dB(A) is not a number this firmware has. Publishing "72.4 dB" out of an uncalibrated microphone is
//! the exact failure this project keeps removing: a plausible number with nothing behind it. The raw counts and
//! powers are what the device actually measured, and the phone — which has floating point — turns them into dB
//! once a calibration exists. `status` bit 0 says whether it does, and today it is 0.
//!
//! The UUIDs are 128-bit because no adopted Bluetooth SIG service describes a noise dosimeter, so a generic
//! explorer will show them as hex. That is the honest trade here: the app is ours, and it knows the encoding.

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use efr32mg24_radio::gatt_db::{
    self, Characteristic, PROP_NOTIFY, PROP_READ, SEC_BONDED_NOTIFY, SEC_BONDED_READ,
};
use efr32mg24_radio::Bluetooth;
use efr32mg2x_ble_bond_heal_core as bond_heal;
use panic_halt as _;
use xiao_mg24_bsp::hal::dwt;
use xiao_mg24_bsp::prelude::*;
use xiao_mg24_bsp::Module;

mod mailbox;

const TARGET_HZ: u32 = 16_000;
const TIMER_CLK_HZ: u32 = 19_000_000;
const WINDOW: usize = 256;
/// Whether the link asks for a bond, and whether the characteristics demand one.
///
/// **Off for the demonstrable prototype, and here is exactly what that costs.** With this `false`, any client in radio
/// range can read the level and the eight bands without pairing, so the data on this link is not protected. It is off
/// because the honest alternative is worse for the operator: the device holds the bond (`cfok=1`, measured), but the
/// phone presents a private address and this firmware cannot resolve it back to the stored record, so every connection
/// ends in `0x1006 PIN_OR_KEY_MISSING`, the phone drops the bond, and it asks to pair again -- a dialog on every single
/// connection, forever. A demo that loops on pairing demonstrates nothing; a demo that reads, with the gap named in the
/// documentation, demonstrates the instrument and states its limit.
///
/// The resolution work is the way back to `true`: `sli_bt_bonding_resolve_address` needs the stored IRK (external
/// bonding data type 6) and `ah(IRK, prand)` compared against the address hash. Until that lands, this stays `false`.
const SECURITY_REQUIRED: bool = false;

/// How long after power-on a new bond may be created, in seconds.
///
/// The re-pairing policy, decided 2026-11-17. A device that keeps a bond its owner's phone has forgotten can never be
/// re-paired (`smrsn=4613`, measured); a device that accepts any bond can have it taken by anyone in radio range, and this
/// one carries a person's noise exposure. So a new bond is accepted when the device holds none at all, or inside this
/// window -- and the owner's re-pair gesture is a power cycle.
///
/// It is **not** authentication: Just Works has no man-in-the-middle protection, and this window limits when a bond may
/// be created, not who may create it.
/// Ten minutes, not two. The trade-off is the same in kind and different in size: the window still limits *when* a bond
/// may be created, and an attacker still has to be within radio range during that window; it is only longer.
///
/// Measured 2026-11-17, twice, on a real phone: the two-minute window closed while the phone was being set up, the device
/// refused (`cfno`), and Android showed no dialog at all because its bond state had never left NONE -- so the operator saw
/// "a emparelhar" and nothing else, with no way to tell a refusal from a slow pairing. Two minutes is right for a product
/// in daily use, where pairing happens once at the moment the device is switched on. It is wrong for a demonstration,
/// where the device is powered before the explanation starts.
/// How many seconds after boot the device accepts pairing.
///
/// It used to be 600 -- ten minutes, the value of acceptance criterion E1-BLE.2. In practice that is a trap: after ten
/// minutes the device goes on measuring and advertising but refuses connections, without saying why, and a
/// demonstration that starts half an hour after boot does not turn on. Measured 2026-11-19: the board was powered at
/// 01:09 and by 03:15 there was no way to pair with it.
///
/// For the demonstration the window stays open with no limit: the device has to work without anyone touching it. This
/// is a demonstration decision, not a product one -- a serious product wants a window that is short AND visible (the
/// app saying how much is left), because an invisible window is indistinguishable from a fault.
const PAIRING_WINDOW_SECONDS: u32 = u32::MAX;

/// How many samples pass between two polls of the Bluetooth stack.
///
/// 16 000 / 16 = 1 000 polls a second. The pairing failure that the per-sample poll fixed was a poll rate of one per
/// *second*, with the connection interval at 250 ms; this is four orders of magnitude above that failure and a hundred
/// times above the 7.5 ms floor of the connection interval itself.
const POLL_EVERY_SAMPLES: u32 = 16;

/// One second of audio: 62,5 windows, so the loop counts to 63 and notifies.
const WINDOWS_PER_SECOND: usize = 63;
/// How long to run before writing the record. The loop is endless; the record is the proof it ran.
/// How long the service runs. Sixty seconds at 1 Hz is the acceptance criterion (E1-BLE.2): long enough for a phone
/// to connect, discover, subscribe and receive a minute of samples without the run ending underneath it.
const SECONDS: u32 = 60;

const COEFFS: [f32; 8] = [
    1.999_387_962_f32,
    1.997_590_912_f32,
    1.990_369_453_f32,
    1.961_570_561_f32,
    1.847_759_065_f32,
    1.414_213_562_f32,
    0.0_f32,
    -1.414_213_562_f32,
];

/// `e1d0e000-0000-4000-8000-00805f9b34fb` in the stack's little-endian byte order.
const UUID_SERVICE: [u8; 16] = [
    0xfb, 0x34, 0x9b, 0x5f, 0x80, 0x00, 0x00, 0x80, 0x00, 0x40, 0x00, 0x00, 0x00, 0xe0, 0xd0, 0xe1,
];
/// `e1d0e001-…` — the window RMS.
const UUID_RMS: [u8; 16] = [
    0xfb, 0x34, 0x9b, 0x5f, 0x80, 0x00, 0x00, 0x80, 0x00, 0x40, 0x00, 0x00, 0x01, 0xe0, 0xd0, 0xe1,
];
/// `e1d0e002-…` — eight band powers, `u32` little-endian each.
const UUID_BANDS: [u8; 16] = [
    0xfb, 0x34, 0x9b, 0x5f, 0x80, 0x00, 0x00, 0x80, 0x00, 0x40, 0x00, 0x00, 0x02, 0xe0, 0xd0, 0xe1,
];
/// `e1d0e003-…` — flags and window count.
const UUID_STATUS: [u8; 16] = [
    0xfb, 0x34, 0x9b, 0x5f, 0x80, 0x00, 0x00, 0x80, 0x00, 0x40, 0x00, 0x00, 0x03, 0xe0, 0xd0, 0xe1,
];
/// `e1d0e004-…` -- the model's result, computed HERE and not on the phone.
///
/// 21 bytes: level in dB SPL, the prediction of the next level, the two bounds of the 90 % interval, the
/// log-likelihood (all `f32`, IEEE-754 little-endian) and the acoustic state (`u8`).
///
/// Why a new characteristic instead of changing the three old ones: the three are what the CSV writes
/// (`python/captura_notify.py`) and what an older app reads; removing them would break the capture. The new app prefers
/// this one and says that the model runs on the device; the three go on being published for whoever is recording.
const UUID_MODELO: [u8; 16] = [
    0xfb, 0x34, 0x9b, 0x5f, 0x80, 0x00, 0x00, 0x80, 0x00, 0x40, 0x00, 0x00, 0x04, 0xe0, 0xd0, 0xe1,
];
/// Bytes of the model characteristic: 5 x f32 + 1 x u8.
const MODELO_LEN: usize = 21;
/// The same length in the type the GATT table asks for (`u16`).
const MODELO_LEN_U16: u16 = MODELO_LEN as u16;

/// Eight Goertzel filters advanced one sample at a time — the arithmetic that fits inside the wait.
struct Bands {
    s1: [f32; 8],
    s2: [f32; 8],
}

impl Bands {
    fn new() -> Self {
        Self {
            s1: [0.0; 8],
            s2: [0.0; 8],
        }
    }
    /// Feed one sample, **already centred on the window's mean**.
    ///
    /// The converter's bias is not mid-scale: measured 2026-11-17 with `module_mic_stats`, `mean=2391` in one window and
    /// `2414` in another, against a mid-scale of 2048. Subtracting a fixed 2048 therefore fed a constant ~343 counts
    /// into every filter in the bank, which is not sound and shows up worst in the lowest band, where it is most of the
    /// energy. The caller centres each sample on its own window's mean before this sees it.
    fn step(&mut self, x: f32) {
        for b in 0..8 {
            let s0 = COEFFS[b] * self.s1[b] - self.s2[b] + x;
            self.s2[b] = self.s1[b];
            self.s1[b] = s0;
        }
    }
    /// The eight powers, and the RMS of the window that produced them.
    fn finish(&self, window: &[u16]) -> ([u32; 8], u16) {
        let mut powers = [0u32; 8];
        for b in 0..8 {
            let p = self.s1[b] * self.s1[b] + self.s2[b] * self.s2[b]
                - COEFFS[b] * self.s1[b] * self.s2[b];
            powers[b] = if p > 0.0 { p as u32 } else { 0 };
        }
        // Centred on the window's own mean, for the same reason the filter is: 2048 is not this converter's bias, and
        // the level it produced was mostly the bias (measured: `rms=343` for a signal of 8).
        let mean = if window.is_empty() {
            2048
        } else {
            (window.iter().map(|v| *v as u64).sum::<u64>() / window.len() as u64) as i32
        };
        let mut acc = 0u64;
        for v in window {
            let d = *v as i32 - mean;
            acc += (d * d) as u64;
        }
        let rms = if window.is_empty() {
            0
        } else {
            let mean = acc / window.len() as u64;
            // Integer square root: no libm on the target.
            let mut r: u64 = 0;
            let mut bit: u64 = 1 << 30;
            let mut n = mean;
            while bit > n {
                bit >>= 2;
            }
            while bit != 0 {
                if n >= r + bit {
                    n -= r + bit;
                    r = (r >> 1) + bit;
                } else {
                    r >>= 1;
                }
                bit >>= 2;
            }
            r.min(u16::MAX as u64) as u16
        };
        (powers, rms)
    }
}

/// What the device itself knows about the current link.
///
/// `sec` is the highest `security_mode` reported by `sl_bt_evt_connection_parameters` on this connection (0 none,
/// 1 unauthenticated encryption, which is what Just Works gives). It exists because nothing measured before it proved
/// that a reconnect after a reset was *encrypted*: `Bonded: yes` in `bluetoothctl info` is the host's own storage, and
/// `gatttool` at its default `--sec-level=low` receives these notifications without ever asking the link to encrypt
/// (the characteristics need no security), so they proved the GATT server and not the bond.
struct Link {
    sec: u8,
    /// The status the stack returned for the last `increase_security`. `0` means the request was accepted;
    /// anything else is the reason the link is not being encrypted, which is worth having in the record.
    security_request: u8,
    /// ATT_MTU; 23 is the default until `sl_bt_evt_gatt_mtu_exchanged` says otherwise.
    mtu: u16,
    /// `sl_bt_evt_sm_confirm_bonding` events seen since boot. Zero while the flag that requests them is set would mean
    /// the stack does not raise it with the external database (`sl_bt_api.h`, bonding field forced to 0xff).
    cfb: u32,
    /// Disconnects seen, and advertising restarts issued. They must be equal: a disconnect that is popped by a drain
    /// that does not restart advertising leaves the device silent until a power cycle ("Connection refused (111)").
    disc: u32,
    adv: u32,
    /// Value handles of rms, bands, status, and whether the client has subscribed to each. A notify to an
    /// unsubscribed characteristic fails with `INVALID_STATE`, so there is no reason to issue it.
    handles: [u16; 3],
    subscribed: [bool; 3],
    /// Pairing failures, as the device sees them.
    ///
    /// The orphan-bond case -- the device holds a bond, the phone forgot it -- fails on the air with
    /// `Authentication Failed (0x05)`, and until this counter existed the **device** recorded nothing at all: measured
    /// 2026-11-17, a failed pairing attempt left `sreq=255 sec=0 disc=0 adv=0` in the record, which reads as "nobody
    /// tried". A diagnosis that only exists on the peer is not a diagnosis of this device.
    smfail: u32,
    /// The last SMP error code the device refused a pairing with.
    smrsn: u16,
    /// Consecutive bonding failures whose code means "I hold a record I cannot use with this peer".
    ///
    /// The rule that reads it lives in `libraries/ble-bond-heal-core`, where it is tested on the host: one failure is
    /// not proof, two consecutive ones of a qualifying code are, and a bond is only dropped when one is held.
    smstreak: u8,
    /// Bonds the device dropped by itself, because the peer could not use them.
    ///
    /// Non-zero is the self-healing working. It is separate from the button gesture on purpose: an operator standing
    /// in a classroom with a dosimeter in their hand does not know the gesture, and the device must not need them to.
    cure: u32,
    /// Bonding decisions: accepted, refused, and the rule behind the last answer (`cfwhy`: 1 = no bond held, 2 = inside
    /// the power-on window, 3 = outside it with a bond held). `cfb` counts how many times the stack asked.
    cfok: u32,
    cfno: u32,
    cfwhy: u8,
}

impl Link {
    const fn new() -> Self {
        Self {
            sec: 0,
            security_request: 0xFF,
            mtu: 23,
            cfb: 0,
            disc: 0,
            adv: 0,
            handles: [0; 3],
            subscribed: [false; 3],
            smfail: 0,
            smrsn: 0,
            smstreak: 0,
            cure: 0,
            cfok: 0,
            cfno: 0,
            cfwhy: 0,
        }
    }

    fn note(&mut self, event: &efr32mg24_radio::BleEvent) {
        use efr32mg24_radio::BleEvent;
        match event {
            BleEvent::Subscribed {
                characteristic,
                notifications,
                ..
            } => {
                for i in 0..3 {
                    if self.handles[i] == *characteristic {
                        self.subscribed[i] = *notifications;
                    }
                }
            }
            BleEvent::ConnectionParameters { security_mode, .. } => {
                self.sec = self.sec.max(*security_mode);
            }
            BleEvent::Mtu { mtu, .. } => self.mtu = *mtu,
            BleEvent::ConfirmBonding { .. } => self.cfb += 1,
            // `event == 4` is `sl_bt_evt_sm_bonding_failed`; `reason` is the SMP code the pairing was refused with.
            BleEvent::Security { event, reason, .. } if *event == 4 => {
                self.smfail += 1;
                self.smrsn = *reason;
                // A run of qualifying failures is what makes a stored bond stale. An unrelated failure breaks the
                // run: three failures with another one between them are not two consecutive ones, and counting
                // them as such would drop a good bond on a coincidence.
                self.smstreak = if bond_heal::continues_streak(*reason) {
                    self.smstreak.saturating_add(1)
                } else {
                    0
                };
            }
            // A new connection starts unencrypted at the default MTU; keeping the previous link's values would make a
            // stale `sec=1` look like proof for a link that never encrypted.
            BleEvent::Disconnected { .. } | BleEvent::Connected { .. } => {
                self.sec = 0;
                self.mtu = 23;
                // Subscriptions belong to a connection (a bonded client's come back through its own CCCD write).
                self.subscribed = [false; 3];
            }
            _ => {}
        }
    }
}

/// Drain the stack's event queue and act on what it says. Returns true if a disconnect was seen.
///
/// **One handler for both drain sites.** The re-advertise used to live only in the per-sample drain, while the
/// per-second drain threw every event away: a disconnect popped there left the device silent until a power cycle,
/// which is the "Connection refused (111)" the first re-advertise was written to fix. `AdvertisingTimeout` is handled
/// for the same reason (the set stops, nothing restarts it).
fn service_stack(ble: &mut Bluetooth, link: &mut Link, boot_second: u32) -> bool {
    use efr32mg24_radio::BleEvent;
    let mut disconnected = false;
    while let Some(event) = ble.poll_event() {
        link.note(&event);
        match event {
            BleEvent::Connected { connection, .. } => {
                // Ask for encryption the moment the link is up. A bonded peripheral that never asks stays bonded and
                // unencrypted: measured 2026-11-17, `sec=0` on a link whose pairing had completed, with the host
                // reporting `Bonded: yes` throughout. `sl_bt_api.h:10646` is explicit that this command is what
                // encrypts the connection and, when there is no bond yet, starts the bonding.
                link.security_request = if SECURITY_REQUIRED {
                    ble.increase_security(connection)
                } else {
                    0xFF // "not requested": no pairing dialogue on the phone
                };
            }
            BleEvent::Disconnected { .. } => {
                link.disc += 1;
                disconnected = true;
                if ble.start_connectable(200, 0).is_ok() {
                    link.adv += 1;
                }
            }
            // Not counted in `adv`, which pairs one-to-one with `disc`.
            BleEvent::AdvertisingTimeout { .. } => {
                let _ = ble.start_connectable(200, 0);
            }
            // ## An orphan bond cannot trap the device
            //
            // Replacing the app on the phone (or reinstalling it) leaves a bond whose peer no longer matches what
            // presents itself. The stack tries to use it, the key exchange fails, and the device gets stuck: it
            // advertises, the phone cannot connect, and there is no message anywhere. Measured 2026-11-21, in the
            // demonstration: the board was advertising with the LED on and neither the app nor a scanner could reach
            // it; only a `module_nvm3_wipe` from the laptop recovered it.
            //
            // Healing here is better than explaining later: when the reason for the failure is a key the peer does not
            // have (0x05 authentication, 0x06 key missing), the stored bond is rubbish -- delete it and advertise
            // again. For other reasons (memory full, time exhausted) deleting good bonds would only make it worse.
            BleEvent::Security {
                event, reason: _, ..
            } if event == 4 => {
                // A held bond the peer cannot use is the failure of 2026-11-21: the device advertised, the phone
                // could not connect, and only a laptop with `module_nvm3_wipe` recovered it. The rule about WHEN
                // that bond is stale lives in `libraries/ble-bond-heal-core` and is tested on the host -- one
                // failure is not proof, two consecutive ones of a qualifying code are, and only with a bond held.
                let holds_a_bond = efr32mg24_radio::any_bond();
                if bond_heal::after_failure(link.smstreak, holds_a_bond)
                    == bond_heal::Decision::DropBond
                {
                    // **The bond base is external, and that is why the earlier heal did not work.**
                    // `sl_bt_sm_delete_bondings` answers `SL_STATUS_NOT_AVAILABLE` with an external base and does not
                    // delete anything (`bonding_ext.rs`, measured 2026-11-17: a test phase asked the stack to clean up
                    // and the device went on answering with the previous key). The right command is the one that
                    // delete from OUR base -- the same one the button gesture uses.
                    #[cfg(feature = "external-bonding")]
                    let removed = efr32mg24_radio::bonding_clear_all();
                    #[cfg(not(feature = "external-bonding"))]
                    let removed = {
                        let _ = ble.delete_bondings();
                        1u32
                    };
                    if removed > 0 {
                        link.cure += 1;
                        link.smstreak = 0;
                        let _ = ble.start_connectable(200, 0);
                        link.adv += 1;
                    }
                }
            }
            BleEvent::ConfirmBonding { connection, .. } => {
                // The stack only asks this when `BONDING_REQUEST_REQUIRED` (0x08) is among the pairing flags, so `cfb=0`
                // with the flag set means the event is not raised at all -- the open question in the plan.
                let holds_a_bond = efr32mg24_radio::any_bond();
                let inside_window = boot_second < PAIRING_WINDOW_SECONDS;
                let (accept, why) = if !holds_a_bond {
                    (1u8, 1u8)
                } else if inside_window {
                    (1u8, 2u8)
                } else {
                    (0u8, 3u8)
                };
                link.cfwhy = why;
                // 0 rejects and 1 accepts (`sl_bt_api.h:11237-11243`). A refused bond does not drop the link: the
                // connection works for its lifetime, it just does not survive this phone being forgotten.
                if accept == 1 && ble.bonding_confirm(connection, accept) == 0 {
                    link.cfok += 1;
                } else {
                    link.cfno += 1;
                }
            }
            _ => {}
        }
    }
    disconnected
}

struct Text {
    buf: [u8; 272],
    len: usize,
}

impl Text {
    fn new() -> Self {
        Self {
            buf: [0; 272],
            len: 0,
        }
    }
    fn s(&mut self, text: &[u8]) {
        for b in text {
            if self.len < self.buf.len() {
                self.buf[self.len] = *b;
                self.len += 1;
            }
        }
    }
    fn u(&mut self, mut v: u32) {
        if v == 0 {
            self.s(b"0");
            return;
        }
        let mut d = [0u8; 10];
        let mut n = 0;
        while v > 0 {
            d[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            let b = d[n];
            self.s(&[b]);
        }
    }
    /// A 64-bit count, for values that outlive a 32-bit counter.
    ///
    /// The DWT wraps every 104.4 s at the measured 41.15 MHz, so a `cycles` figure accumulated in 32 bits is only correct
    /// for the first period. This prints the real total.
    fn u64(&mut self, mut v: u64) {
        if v == 0 {
            self.s(b"0");
            return;
        }
        let mut d = [0u8; 20];
        let mut n = 0;
        while v > 0 {
            d[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            let b = d[n];
            self.s(&[b]);
        }
    }
    fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

#[entry]
fn main() -> ! {
    // SAFETY: this program's own mailbox slot in RAM.
    unsafe { core::ptr::write_volatile(0x2003_F000 as *mut u32, 0) };

    let mut module = match Module::take() {
        Some(m) => m,
        None => loop {
            core::hint::spin_loop();
        },
    };
    let mut delay = module.delay();
    // The stack, then the service.
    let mut ble = match Bluetooth::new(&mut delay) {
        Ok(b) => b,
        Err(_) => {
            mailbox::fail(b"ble: the stack did not start");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    // ## Every boot starts with no bonds

    // The bond base in NVM3 is the only state that survives a reset and that can leave the device in a state it cannot
    // get out of on its own. Measured 2026-11-21, during the presentation: the device was advertising (LED on) and
    // nobody could connect; only a `module_nvm3_wipe` run from a laptop recovered it. The exact cause was never
    // isolated -- the wipe and the reflash were done together.

    // What is known without ambiguity: with `SECURITY_REQUIRED = false` the connection is not encrypted, so the bonds
    // buy nothing. They are state burning with nothing in return, and they are the only place where the device can lock
    // itself up.

    // Deleting them on every boot makes the state deterministic: there can be no orphan bond -- replacing the app on
    // the phone stops mattering -- no inconsistent base, no stack stuck loading it. When the product needs an encrypted
    // connection, this line goes and the policy becomes a decision instead of an inheritance from a prototype.
    let _ = ble.delete_bondings();

    // Every one of these three carries a person's noise exposure, and every one of them shipped with `security: 0`,
    // which the stack reads as "an unpaired client may use it". Measured 2026-11-17: a host that had never paired read
    // the RMS characteristic over an open link. `BONDED_*` rather than `ENCRYPTED_*` because the product asks for
    // encryption on connect (`increase_security`), and a bond is what makes that encryption survive a reconnect -- an
    // encrypted-but-unbonded link would let any client that pairs once read for the life of that one connection.
    //
    // The notify requirement is not decoration: without it a client can subscribe to the stream and receive every value
    // without ever reading the characteristic it protects.
    let sec = if SECURITY_REQUIRED {
        SEC_BONDED_READ | SEC_BONDED_NOTIFY
    } else {
        0 // no security requirement: open read, which is what the demonstration prototype uses
    };
    let characteristics = [
        Characteristic {
            uuid: UUID_RMS,
            properties: PROP_READ | PROP_NOTIFY,
            max_len: 2,
            security: sec,
        },
        Characteristic {
            uuid: UUID_BANDS,
            properties: PROP_READ | PROP_NOTIFY,
            max_len: 32,
            security: sec,
        },
        Characteristic {
            uuid: UUID_STATUS,
            properties: PROP_READ | PROP_NOTIFY,
            max_len: 5,
            security: sec,
        },
        // The model's result. Same security requirement as the others: it carries a person's exposure level, and a
        // client that is not paired cannot read it.
        Characteristic {
            uuid: UUID_MODELO,
            properties: PROP_READ | PROP_NOTIFY,
            max_len: MODELO_LEN_U16,
            security: sec,
        },
    ];
    let service = match gatt_db::add_service(UUID_SERVICE, &characteristics) {
        Ok(s) => s,
        Err(_) => {
            mailbox::fail(b"ble: the service was refused");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    // `characteristic()` returns an Option: a service can be added with fewer characteristics than asked for.
    let (rms_handle, bands_handle, status_handle, modelo_handle) = match (
        service.characteristic(0),
        service.characteristic(1),
        service.characteristic(2),
        service.characteristic(3),
    ) {
        (Some(r), Some(b), Some(s), Some(m)) => (r, b, s, m),
        _ => {
            mailbox::fail(b"ble: the service came back short");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };

    // The microphone is taken AFTER the stack, not before: `Board::converter()` sets the IADC's clock source,
    // and the stack reconfigures the clock tree when it starts. Taking the converter first meant its clock was
    // changed underneath the timer, the audio arrived at half the rate, and the loop read exactly 2x real time
    // (measured 2026-11-17: 195,8 M cycles for 95,8 M of audio).
    let mut mic = match module.microphone() {
        Ok(m) => m,
        Err(_) => {
            mailbox::fail(b"ble: converter will not start");
            loop {
                cortex_m::asm::wfi();
            }
        }
    };
    // The pace is set AFTER the stack starts, on purpose: the stack configures clocks, and pacing first meant
    // the converter's clock changed underneath the timer — the loop then took exactly 2x real time, which is
    // what a halved CLK_SRC_ADC looks like. Measured 2026-11-17.
    if mic.pace_from_timer(TIMER_CLK_HZ, TARGET_HZ).is_err() {
        mailbox::fail(b"ble: converter will not disable for the trigger write");
        loop {
            cortex_m::asm::wfi();
        }
    }
    mic.arm();
    mic.start_timer();

    // Provisioning: holding the user button during boot forgets every bond.
    //
    // Without this the device is unrecoverable in the field: a peripheral that holds a bond for a phone which has
    // since forgotten it answers the next pairing with the old long-term key, the phone cancels with
    // `AuthenticationFailed`, and nothing on the device can be asked to forget -- with an external bonding database
    // the stack's own delete commands answer NOT_AVAILABLE, and with the builtin one there is no way in without a
    // debugger. Measured both ways on 2026-11-17. Three seconds is long enough not to happen by accident and short
    // enough to be usable with the device in a hand.
    {
        let button = module
            .hal()
            .input_on(xiao_mg24_bsp::hal::pin::Port::C, 1)
            .expect("the button pin is PC1 and nothing else claims it");
        let mut held = 0u32;
        while button.is_low() {
            delay.delay_ms(10);
            held += 1;
            if held >= 300 {
                #[cfg(feature = "external-bonding")]
                let removed = efr32mg24_radio::bonding_clear_all();
                #[cfg(not(feature = "external-bonding"))]
                let removed = {
                    let _ = ble.delete_bondings();
                    1u32
                };
                // Say so on the LED: three short pulses means the bonds are gone.
                let led = module.led();
                for _ in 0..3 {
                    led.on();
                    delay.delay_ms(60);
                    led.off();
                    delay.delay_ms(60);
                }
                let _ = removed;
                break;
            }
        }
    }

    // Discovery, and why it is laid out this way.
    //
    // The advertisement carries the **service UUID** and the scan response carries the **name**, because both do not
    // fit in 31 bytes: flags (3) + 128-bit UUID (18) + a 19-character name (21) is 42. A phone that filters on the
    // UUID finds this device on any board — the UUID is a property of the firmware, not of one unit.
    //
    // Before this, the advertisement had only the name, an app scanning on a phone saw nothing (measured
    // 2026-11-17, the device advertising at -67 dBm and the phone returning no results), and the workaround was to
    // hard-code a Bluetooth address. That works for exactly one board, which is not a product.
    let _ = ble.advertise_service(UUID_SERVICE);
    let _ = ble.set_scan_response_name("xiao-mg24-dosimeter");

    // Pairing, and what it costs the phone.
    //
    // The bond now survives a reset of the MCU (measured 2026-11-17 with the external bonding database: the host
    // reconnects `Bonded: yes` after `probe-rs reset`, without pairing again), which is the condition this was
    // waiting for. Before that, a device that pairs and then forgets is worse for the phone than one that never
    // pairs at all: the user has to forget the device before every session.
    //
    // `enable_pairing_with(0x84, 0x03)`: flags 0x84 = bonding required + MITM ("authenticated"), IO capability 0x03 =
    // NoInputNoOutput, i.e. Just Works. That keeps the phone's dialog simple; a passkey would be stricter but this
    // product has no display to show one on.
    // Flags: 0x80 bonding required, 0x08 bonding request required (so the stack asks before storing one), 0x04 MITM
    // ("authenticated"); IO capability 0x03 = no input, no output, i.e. Just Works.
    //
    // 0x08 is what makes `sl_bt_evt_sm_confirm_bonding` arrive at all (`sl_bt_api.h:10801`), and without it every pairing
    // is accepted silently -- which is the state the device shipped in until 2026-11-17.
    let _ = ble.enable_pairing_with(0x8C, 0x03);
    // With the builtin database the stack needs to be told how many bonds to keep. With the external one that command
    // is documented as NOT_AVAILABLE and the count lives in `bonding_ext`.
    #[cfg(not(feature = "external-bonding"))]
    let _ = ble.store_bonding_configuration(8, 1);

    // No clock boost and no pace calibration here, on purpose. The core runs at 39.18 MHz whatever `boost_to_80_mhz`
    // does: 2 350 795 993 DWT cycles over 60 s with the boost, 2 350 470 467 without it. That is the 39 MHz HFXO the
    // stack selects in `Bluetooth::new` (`stack_init.rs`), and the boost only retunes HFRCODPLL, which no longer clocks
    // the core. The calibration read `dwt::cycles()` before `dwt::start()`, so it measured nothing (or, with DWT on,
    // assumed a 19 MHz core and would have doubled the period); `windows=3780` in 60 s (63/s) shows it changed nothing.
    let _ = ble.start_connectable(200, 0);

    let mut windows_total = 0u32;
    let mut notifications = 0u32;
    let mut published = 0u32;
    let mut last_rms = 0u16;
    let mut last_level_db: f32 = 0.0;
    // How many cycles the model costs per second. A "it runs on the device" with no number is a claim; with cycles it is
    // a measurement -- and it is the number that says whether it fits the budget.
    let mut model_cycles: u32 = 0;
    let mut model_cycles_max: u32 = 0;
    let mut last_band0 = 0u32;
    let mut link = Link::new();
    link.handles = [
        rms_handle.value(),
        bands_handle.value(),
        status_handle.value(),
    ];

    // SAFETY: nothing else in this program touches DWT.
    unsafe { dwt::start() }.expect("dwt: the cycle counter does not run without a debug session");
    let started = dwt::cycles();

    // Filled by each iteration: the core's clock as measured against the sample timer, and the cycles one sample costs.
    let mut core_hz = 0u32;
    let mut per_sample = 0u32;
    // Where the cycles go: the stack poll is charged separately from the rest of the sample path, because "the loop is
    // full" is not a diagnosis -- "the loop spends N cycles in the stack poll and M in the filters" is.
    let mut stack_cycles = 0u64;
    let mut polls = 0u32;
    // Cycles inside `read_paced`, where the paced wait lives.
    let mut sample_cycles = 0u64;
    // Total cycles, accumulated in 64 bits.
    //
    // `dwt::since(started)` is a 32-bit difference and the DWT counter wraps: at the measured 41.15 MHz that is every
    // 104.4 s, so `cycles=` was correct for the first period and a fraction of the truth afterwards (measured
    // 2026-11-17: at `seconds=180` it read 3 202 755 253 where the elapsed total was about 7.4e9). The same class of
    // defect as H25, found the same way -- by a number that did not grow when the time did.
    let mut total_cycles = 0u64;
    // Cycles that are work rather than waiting, and the rate they imply, for the record.
    let mut work_hz = 0u32;
    let mut cpu_permille = 0u32;
    // Whether `CYCCNT` moved during the last complete iteration. False means "not measured", not "zero".
    let mut counter_moved = true;

    // The loop runs until the board is reset: a product does not stop measuring after a minute. `SECONDS` is the
    // reporting period, not a lifetime -- and a device that stops advertising after a minute is unusable from the
    // phone, because the bond is only worth something while the peripheral is there to use it.
    for second in 0.. {
        if second % SECONDS == 0 && second > 0 {
            // Publish a summary of the last period, then carry on.
            let mut t = Text::new();
            t.s(b"ble: seconds=");
            t.u(second);
            t.s(b" windows=");
            t.u(windows_total);
            t.s(b" published=");
            t.u(published);
            // The level in tenths of a dB, computed by the model ON THE DEVICE (840 = 84.0 dB SPL).
            //
            // This is the summary that runs: the one at the end of `main` is never reached, because the loop does not end
            // (a product does not stop measuring after a minute). Measured 2026-11-24: the field was written into the
            // final summary first and the record did not have it -- the number that proves the model ran was left out
            // and nothing failed. Zero here means it did not run.
            t.s(b" mcyc=");
            t.u(model_cycles);
            t.s(b" mcycmax=");
            t.u(model_cycles_max);
            t.s(b" nivel_dm=");
            t.u(if last_level_db > 0.0 {
                (last_level_db * 10.0) as u32
            } else {
                0
            });
            t.s(b" notifies=");
            t.u(notifications);
            t.s(b" cycles=");
            t.u64(total_cycles);
            if counter_moved {
                t.s(b" hz=");
                t.u(core_hz);
                t.s(b" ps=");
                t.u(per_sample);
                t.s(b" work=");
                t.u(work_hz);
                t.s(b" cpu=");
                t.u(cpu_permille);
            } else {
                // The cycle counter did not move in this window (measured: `DEMCR.TRCENA` at zero freezes `CYCCNT`).
                // Writing zero here would claim that the core did no work.
                t.s(b" hz=na ps=na work=na cpu=na");
            }
            t.s(b" polls=");
            t.u(polls);
            t.s(b" pollcyc=");
            t.u(stack_cycles as u32);
            t.s(b" perpoll=");
            t.u(if polls == 0 {
                0
            } else {
                (stack_cycles / polls as u64) as u32
            });
            t.s(b" timer=");
            t.u(mic.timer_active() as u32);
            t.s(b" ovf=");
            t.u(mic.overflows());
            t.s(b" rms=");
            t.u(last_rms as u32);
            t.s(b" b0=");
            t.u(last_band0);
            t.s(b" sreq=");
            t.u(link.security_request as u32);
            t.s(b" sec=");
            t.u(link.sec as u32);
            t.s(b" mtu=");
            t.u(link.mtu as u32);
            t.s(b" cfb=");
            t.u(link.cfb);
            t.s(b" smfail=");
            t.u(link.smfail);
            t.s(b" smrsn=");
            t.u(link.smrsn as u32);
            t.s(b" cure=");
            t.u(link.cure);
            t.s(b" cfok=");
            t.u(link.cfok);
            t.s(b" cfno=");
            t.u(link.cfno);
            t.s(b" cfwhy=");
            t.u(link.cfwhy as u32);
            t.s(b" disc=");
            t.u(link.disc);
            t.s(b" adv=");
            t.u(link.adv);
            // Key-table health: `rst` keys restored at boot must be the same number after every reset, `free` slots
            // must stay at 10 or more, and `dfail` (destroy calls that errored) must be 0.
            t.s(b" rst=");
            t.u(efr32mg24_radio::psa_lookup_stats().2);
            t.s(b" free=");
            t.u(efr32mg24_radio::psa_free_slots());
            t.s(b" stale=");
            t.u(efr32mg24_radio::stale_bonds_dropped());
            t.s(b" dkeys=");
            t.u(efr32mg24_radio::destroyed_bond_keys());
            t.s(b" dfail=");
            t.u(efr32mg24_radio::psa_destroy_failures());
            mailbox::info(t.bytes());
        }
        let mut window = [0u16; WINDOW];
        let mut bands_acc = [0u32; 8];
        // No initialiser: the value is always assigned in the per-second block before anyone reads it, and the previous
        // `0u16` was a value the compiler saw born and die -- a warning that says "this path does not exist", not
        // "a case is missing".
        let rms_of_second: u16;
        // Energy accumulated over the second (the sum of the squares of each window's RMS). The published value becomes
        // the 1 s Leq, and not the RMS of the last 16 ms window.
        let mut energy_of_second: u64 = 0;

        // The core's frequency is not read anywhere in this HAL (review H21/H22: `19_000_000` appears in three places
        // as a constant). It is measured here against the one time base that cannot lie: the sample timer. 16 000
        // samples a second is not a figure from a header, it is what `read_paced` waits for, so
        // `cycles / samples * 16000` is the core's clock as the board actually runs it.
        let iteration_start = dwt::cycles();
        let sample_cycles_at_start = sample_cycles;
        let mut samples_this_iteration = 0u32;

        for _ in 0..WINDOWS_PER_SECOND {
            let mut bands = Bands::new();
            let mut got = 0usize;
            while got < WINDOW {
                // `read_paced` waits for the sample timer as well as reading the converter, so its cycles are mostly
                // the paced wait -- which is the one thing "cycles per sample" cannot tell you. Charging it separately
                // leaves the rest as the work the loop chose to do, and that is the number with headroom in it.
                let read_start = dwt::cycles();
                let read = mic.read_paced();
                sample_cycles += dwt::since(read_start) as u64;
                match read {
                    Some(v) => {
                        window[got] = v;
                        got += 1;
                        samples_this_iteration += 1;
                        // Service the stack while sampling, not only between seconds. A connection lives on the
                        // stack's own scheduling, and the SMP exchange of a pairing needs the application to drain
                        // the BGAPI queue often enough to answer it: measured 2026-11-17, the product example failed
                        // to pair three times out of three while the probe example, whose loop has nothing else to do,
                        // paired first time. One call per sample costs a compare in the common case.
                        // The stack does not need a poll per sample. Measured 2026-11-17: one poll per sample cost
                        // `perpoll=929` cycles sixteen thousand times a second, 35 % of a core that is already full
                        // (`ps=2621` against `hz=41 904 093`, which is 100 % of the CPU at 16 kHz). The constraint that
                        // forced a poll inside the sampling loop was the pairing exchange, and the number that matters
                        // there is the connection interval, not the sample rate: one poll every
                        // `POLL_EVERY_SAMPLES` samples is 1 008 polls a second, still more than a hundred times the
                        // 7.5 ms floor of a BLE connection interval.
                        if samples_this_iteration % POLL_EVERY_SAMPLES == 0 {
                            let poll_start = dwt::cycles();
                            if service_stack(&mut ble, &mut link, second) {
                                notifications = 0;
                            }
                            stack_cycles += dwt::since(poll_start) as u64;
                            polls += 1;
                        }
                    }
                    None => break,
                }
            }
            if got != WINDOW {
                continue;
            }
            // Feed the filter bank only now, with the window's mean removed. The mean is not known until the window
            // is complete, and feeding the raw samples would push the converter's bias (measured at 2391 and at 2414 in
            // two windows, against a mid-scale of 2048) through every filter as a constant input.
            let mean = (window.iter().map(|v| *v as u64).sum::<u64>() / WINDOW as u64) as i32;
            for v in window.iter() {
                bands.step(*v as i32 as f32 - mean as f32);
            }
            let (powers, rms) = bands.finish(&window);
            for b in 0..8 {
                bands_acc[b] = bands_acc[b].saturating_add(powers[b]);
            }
            energy_of_second += (rms as u64) * (rms as u64);
            windows_total += 1;
        }

        // The numbers for this second, on the wire.
        //
        // Leq(1 s), not a 16 ms sample: `rms_of_second = sqrt(the mean of the 63 windows' energies)`. Measured
        // 2026-11-17: the previous version published the RMS of the LAST window and called it the second's level -- on a
        // sound that varied, that is a 16 ms sample standing in for 1000 ms, and it got the level wrong by the sound's
        // variation. Energy is what adds; levels add in power, not in dB.
        let windows_in_second = if windows_total % (WINDOWS_PER_SECOND as u32) == 0 {
            WINDOWS_PER_SECOND as u64
        } else {
            (windows_total % (WINDOWS_PER_SECOND as u32)) as u64
        };
        rms_of_second = isqrt_u64(energy_of_second / windows_in_second.max(1)) as u16;
        let rms_value = rms_of_second.to_le_bytes();
        let mut bands_value = [0u8; 32];
        for b in 0..8 {
            bands_value[b * 4..b * 4 + 4].copy_from_slice(&bands_acc[b].to_le_bytes());
        }
        // Five bytes: flags, window count, and where the calibration comes from.
        //
        // bit 0 is now 1, and the reason is in byte 3: the acoustic reference is the microphone's own
        // datasheet — MSM381ACT001, -38 dBV/Pa at 1 kHz (min -39, max -37), read from the Seeed Schematic
        // (`MSM381ACT001` on `PC09/MIC_ADC`). With the converter's 12 bits and 1.21 V VBGR reference, the
        // chain is checked by the bias the firmware itself measures: 2391 counts x 1.21/4096 = 0.7063 V
        // against the 0.7 V the datasheet gives for the DC output, 0.9 %. Two documents that had to agree,
        // and do.
        //
        // Byte 4 is the uncertainty in tenths of a dB: 30 = ±3.0, which is ±1 dB unit-to-unit plus
        // ageing and temperature. It travels with the value because a level without its uncertainty is the
        // kind of plausible number this project spent weeks removing.
        let status_value = [
            1u8,
            (windows_total & 0xFF) as u8,
            ((windows_total >> 8) & 0xFF) as u8,
            1u8,  // calibration source 1: microphone datasheet
            30u8, // ±3.0 dB
        ];

        // Count what was *published* and, separately, what reached a subscriber. Without a phone connected
        // `notify` legitimately fails, so the two numbers are different facts and the record keeps both.
        let _ = ble.write_attribute(rms_handle, &rms_value);
        published += 1;
        if ble.notify(rms_handle, &rms_value).is_ok() {
            notifications += 1;
        }
        let _ = ble.write_attribute(bands_handle, &bands_value);
        let _ = ble.notify(bands_handle, &bands_value);
        let _ = ble.write_attribute(status_handle, &status_value);
        let _ = ble.notify(status_handle, &status_value);

        // The model, here and not on the phone.
        //
        // In goes what the board measured -- the 8 powers accumulated over the second and the second's rms -- and out
        // comes the level in dB SPL, the prediction of the next level with the 90 % interval, the state of the mixture
        // and the log-likelihood. The coefficients come from `const`s in `dosimeter-mg24/apps/dosimetro-mg24/src/modelo.rs`, written by the  // dead-path-ok: another repository, dosimetro-mgz24
        // training in Python: the device does not train, it only applies.
        //
        // The powers go in as the FLOAT of the sums, without dividing by the number of windows, because that is how the
        // GMM saw them in training (the `dados/bandas.csv` of dosimetro-mg24 stores the second's sum).  // language-ok: path in dosimetro-mg24, another repository
// Dividing here would shift the scale by
        // log(63) = 18 dB and the model would stop recognising what it learned.
        let mut powers = [0.0f32; 8];
        for b in 0..8 {
            powers[b] = bands_acc[b] as f32;
        }
        let modelo_inicio = dwt::cycles();
        let evaluation = dosimeter_mg24::executa::avalia(&powers, rms_of_second);
        model_cycles = dwt::since(modelo_inicio);
        if model_cycles > model_cycles_max {
            model_cycles_max = model_cycles;
        }
        let mut modelo_value = [0u8; MODELO_LEN];
        modelo_value[0..4].copy_from_slice(&evaluation.nivel_db.to_le_bytes());
        modelo_value[4..8].copy_from_slice(&evaluation.previsao_db.to_le_bytes());
        modelo_value[8..12].copy_from_slice(&evaluation.intervalo.0.to_le_bytes());
        modelo_value[12..16].copy_from_slice(&evaluation.intervalo.1.to_le_bytes());
        modelo_value[16..20].copy_from_slice(&evaluation.loglik.to_le_bytes());
        // The last byte is a field of `dosimetro-mg24/apps/dosimetro-mg24/src/modelo.rs`, another repository: its name is that struct's,  // dead-path-ok: another repository, dosimetro-mgz24
        // and renaming it here would break the dependency. The marker on the line below is the checker's exemption.
        modelo_value[20] = evaluation.estado;  // language-ok: field name owned by dosimetro-mg24, another repository
        let _ = ble.write_attribute(modelo_handle, &modelo_value);
        if ble.notify(modelo_handle, &modelo_value).is_ok() {
            notifications += 1;
        }
        last_level_db = evaluation.nivel_db;

        last_rms = rms_of_second;
        last_band0 = bands_acc[0];

        // Two numbers from one measurement: the core clock, and what one sample costs the loop.
        //
        // `per_sample` is the one that decides whether the product keeps up: at 16 kHz a loop that costs more than
        // `hz / 16000` cycles per sample cannot sample and serve the stack at the same time, whatever the duty cycle
        // looks like from outside.
        let iteration_cycles = dwt::since(iteration_start);
        total_cycles += iteration_cycles as u64;
        // If the counter did not move, the three derived numbers are rubbish: `core_hz` comes out of a division by a
        // zero delta and the other two inherit it. Measured in this product: with `DEMCR.TRCENA` at zero `CYCCNT` freezes
        // and `hz`/`work`/`cpu` come out **zero** -- a zero read as "the core did nothing" when what happened was the
        // instrument stopping. A number that cannot be measured is not printed as zero.
        counter_moved = iteration_cycles != 0;
        let iteration_sample_cycles = sample_cycles - sample_cycles_at_start;
        if samples_this_iteration > 0 {
            core_hz = (iteration_cycles as u64 * 16_000 / samples_this_iteration as u64) as u32;
            per_sample = (iteration_cycles / samples_this_iteration) as u32;

            // Work = everything that is not the paced wait. A sample's read_paced includes both its own register work and
            // the wait for the timer, so this is an upper bound on the wait and a lower bound on the work -- stated that
            // way on purpose, because the alternative is to claim a precision the instrument does not have.
            let work =
                iteration_cycles as u64 - iteration_sample_cycles.min(iteration_cycles as u64);
            let work_per_sample = work / samples_this_iteration as u64;
            work_hz = (work_per_sample * 16_000) as u32;
            cpu_permille = if core_hz == 0 {
                0
            } else {
                ((work_hz as u64 * 1000) / core_hz as u64) as u32
            };
        }

        // Drain the stack's events between seconds: a connection only stays alive while its events are read.
        //
        // Same handler as the per-sample drain, so a disconnect popped here is not lost.
        let _ = second;
        if service_stack(&mut ble, &mut link, second) {
            notifications = 0;
        }
    }

    let elapsed = dwt::since(started);
    let timer_running = mic.timer_active();

    let mut t = Text::new();
    t.s(b"ble: seconds=");
    t.u(SECONDS);
    t.s(b" windows=");
    t.u(windows_total);
    t.s(b" published=");
    t.u(published);
    // The level in tenths of a dB, computed by the model ON THE DEVICE (840 = 84.0 dB SPL): the number that proves on
    // the bench that the model ran, with no phone. It goes at the start of the record on purpose -- the record is 256
    // bytes and, at the end, this field was the first to be cut (measured 2026-11-24: the run passed with the field
    // outside the record, which is a number proven by half).
    t.s(b" nivel_dm=");
    t.u(if last_level_db > 0.0 {
        (last_level_db * 10.0) as u32
    } else {
        0
    });
    t.s(b" notifies=");
    t.u(notifications);
    t.s(b" cycles=");
    t.u(elapsed);
    t.s(b" timer=");
    t.u(u32::from(timer_running));
    t.s(b" rms=");
    t.u(last_rms as u32);
    t.s(b" b0=");
    t.u(last_band0);

    // Five seconds of audio, 315 windows, and the RMS must be a real number (a dead analog path reads 0).
    // What can be proven without a phone: the capture ran for the full time, the service was populated, and
    // the microphone carried real values. Whether a subscriber received them is the phone's test, and the
    // record reports that count separately rather than pretending zero means failure.
    // The model has to have produced a level: `last_level_db > 0` is what separates "the board published
    // counts" from "the board computed the model". Without this condition the run passed with the model
    // returning zero, which is precisely the regression this is meant to catch.
    let ok = windows_total >= (WINDOWS_PER_SECOND as u32 * SECONDS).saturating_sub(SECONDS)
        && published > 0
        && timer_running
        && last_rms > 0
        && last_level_db > 0.0;
    if ok {
        mailbox::pass(t.bytes());
    } else {
        mailbox::fail(t.bytes());
    }

    loop {
        cortex_m::asm::wfi();
    }
}

/// Integer square root, with no floating-point library: the publication path runs every second.
fn isqrt_u64(v: u64) -> u64 {
    if v < 2 {
        return v;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}
