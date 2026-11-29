# D2f pairing — state of the investigation, 2026-11-17

## What the review established, from the blobs' own code

Disassembly of `smp.c.obj` / `sm.c.obj` inside `libbluetooth_host_efr32xg24_gcc_release.a`:

```
as peripheral, SMP reason 0x0B leaves only two states:
  smp_state_slave_public_key_wait        (no ECDH yet — this is the one that fits pg=pe=pa=0)
  smp_state_slave_dhkey_check_wait       (needs ECDH to have run, so not this)
in public_key_wait: smp_verify_remote_public_key returns non-zero -> movs r1,#11 -> 0x0B on the air
  three ways to fail before psa_import_key:
    debug key used and REJECT_DEBUG_KEYS set     ruled out: our flags 0x04 leave bit 7 clear
    peer key equals our own (zero) buffer        ruled out
    bg_zalloc(sli_psa_context_get_size(6) = 64) returns NULL -> sm_send_system_error(0x1A) -> 0x0B
bonding flags cannot produce 0x0B; public_key_wait has no bonding branch
  -> the "SC_ONLY without BONDING_REQUIRED" theory is refuted
```

That is a mechanism, and it names the state, the function and the air symptom.

## What the board says about the reason

`module_heap_probe`, measured with the stack up, pairing enabled, advertising:

```
heap: inuse=10928  fails=0  viol=0  bad=0  total=14  badsize=0     arena = 65 536 bytes
```

**The arena is 17 % used and no allocation has ever failed.** So "the heap is exhausted" does not hold at steady
state, and the review's fix location (`heap.rs::sl_malloc`) is not obviously the right one.

## The two candidates left

```
1. bg_zalloc(64) does not come from sl_malloc at all, but from the host's system buffer pool
   (SL_BT_CONFIG_BUFFER_SIZE = 8192 — a separate arena). Then the fix is in that pool's configuration, and
   our heap numbers are simply not the numbers that matter.

2. the allocation fails transiently, during the pairing exchange, when the heap is fuller than at the steady
   state measured above. It would need a pairing to be in flight to see it.
```

## The measurement that decides it

Pair from a phone or from the host's dongle, with the device recording, at the moment of failure:

```
heap::stats().1                 (failures — did one happen at all)
heap::last_failed_size()        (the review predicts 64)
the system_error event 0x001A   (the review predicts it arrives just before sm_bonding_failed 0x120B)
the host's system buffer pool   free bytes, if the API exposes it
```

`module_heap_probe` already reports the first two and the audit; the event counters are the missing piece and
belong in the same example so one flash answers both candidates.

## What not to do

Do not raise `ARENA_BYTES` again. It is 64 KiB and 54 KiB of it are free; the file's own comment records that
this constant was already sized once against a pairing failure, and the number did not save the pairing then.
Raise a constant only after a measurement shows the constant is what ran out.

## Update, same day: the SM was not in the build at all, and now the failure has a name

Measured on the board with `module_pairing_probe` (live counters, one pair attempt from a phone):

```
before  sm_cfg=0x000F  SL_STATUS_NOT_SUPPORTED   -> the security manager was compiled OUT
        (config/sl_component_catalog.h had SL_CATALOG_BLUETOOTH_FEATURE_SM_PRESENT commented out)
after   sm_cfg=0x0000  configured;  sm_bond=0x000E SL_STATUS_NOT_AVAILABLE  (bonding database off, needs NVM3)
        conn=1         the phone connects and stays
        sec=1          a security event arrived
        rsn=0x120B     SL_STATUS_BT_SMP_DHKEY_CHECK_FAILED
```

`sl_status.h:303`: *"Indicates to the remote device that the DHKey Check value received doesn't match the one
calculated by the local device."*

So every "pairing fails" observation before this date was **"pairing absent"**, and the 0x0B that was chased in the
review above was measured against a build with no security manager in it. With the manager present, the exchange
runs end to end and fails at the one step that depends on our own elliptic-curve arithmetic.

## What the failure means

LE Secure Connections agrees a shared secret with P-256 ECDH and then each side sends a DHKey check value derived
from that secret. A mismatch means our ECDH result differs from the peer's. The PSA shim's self-test passes because
it compares our own output against our own output — a convention error (byte order of the private key, of the
exported public point, or of the shared secret) is self-consistent and therefore invisible to it.

## The next measurement, which needs no phone

A known-answer test: fix a private key from a published vector, export the public key through the shim, compute the
shared secret against a fixed peer public key, and compare both against a reference implementation (`cryptography`
in Python) on the host. Three values, one comparison each. That is what turns "the crypto is wrong" into "the
crypto reverses bytes in <place>".

## CLOSED for pairing, OPEN for bond storage — measured 2026-11-17

The chain that ended it, each step measured on the board:

```
1. the security manager was compiled out        sm_cfg=0x000F NOT_SUPPORTED
   -> enabling it in sl_component_catalog.h was necessary and not sufficient
2. psa_import_key refused the peer's public key  type 0x4112, 65 bytes, rejected by a multiple-of-8 rule
   -> accepted now (validated with p256::PublicKey::from_sec1_bytes)
3. the PSA shim declared key ids as u64          AAPCS shifts every later argument by one register:
                                                 `data` received 65, and copy_nonoverlapping wrote at 0x41
   -> every extern "C" key id is u32 now, which is what psa_key_id_t is
4. with the bonding database OFF:                ec=1,1,1  gen=1  sec=1 sev=3 (sm_bonded) handle=511
                                                 the phone bonds
5. with the bonding database ON:                 rsn=0x1208 SL_STATUS_BT_SMP_UNSPECIFIED_REASON
                                                 the phone aborts
```

**Therefore the pairing works and the bond storage does not.** The two states differ by one catalogue define, so the
remaining defect is in the path that persists keys: NVM3's flash driver and the region it writes into. That code is
ours (`vendor/nvm3/nvm3_hal_flash.c` plus the flash access behind it), and it can be tested without a phone: write an
object, reset, read it back.

The counters that carry this diagnosis are in `module_pairing_probe` and cost nothing to keep:
`ec` (generate/export/agree), `gen`, `imp` (imports/ successes), `ref` (why the last import was refused), `cmac`
(NIST KAT), `bc` (last PSA entry point, for a fault), `sm` (configure/bondable), `conn`, `sec`/`sev`/`rsn`, and the
heap's `largest`/`inuse`/`fails`.

## Bond storage: three measurements, one defect closed, one still open

`module_nvm3_probe` writes a counter to NVM3, and a `boots` counter in `.uninit` proves a reset actually happened
(SRAM survives a reset, so without that control "read 0 after reset" is indistinguishable from "no reset"):

```
nvm3: boots=1242740210 read=0 previous=0 wrote=1 status=0
nvm3: boots=1242740211 read=0 previous=0 wrote=1 status=0
nvm3: boots=1242740212 read=0 previous=0 wrote=1 status=0
```

The resets happen, `nvm3_writeData` reports success every time, and the object is not found on the next boot.

### Closed on the way: the flash routines were running from flash

```
before   .ram     VMA=0x0802e4ac  LMA=0x0802e4ac   <- MSC_WriteWord executing from the flash it programs
after    .ramfunc VMA=0x20011da4  LMA=0x080384e0   <- 444 bytes, copied by Module::take
```

`memory.x` is the wrong home for that section: cortex-m-rt's `link.x` includes `memory.x` *before* its own `SECTIONS`
and discards a `SECTIONS` of ours (`undefined symbol: __ramfunc_start`). `ramfunc.x` plus a `-T` link argument from
`crates/xiao-mg24-bsp/build.rs` is what works.

This defect was real and independent of the bond: any flash write from this firmware was suspect.

### Still open

The flash region does contain data — 435 of 40960 bytes are non-0xFF, and the value written by an earlier run is
present at offset 968 — so writes reach the flash, while NVM3 does not find the object after a reset. That points at
the page structure NVM3 maintains (page headers, the erase-count/resume logic) rather than at the write itself.

The next instrument is to read NVM3's own view instead of the raw bytes: `nvm3_getObjectInfo` for the key, and the
`nvm3_defaultHandleData` counters (page count, erased pages, object count) recorded in the same mailbox line. That
separates "the object was written and then invalidated" from "the page it went to is never scanned".

Known-good state that must not be lost: **the pairing itself works** (`sm_bonded`, handle 511, `ec=1,1,1`, `gen=1`),
and it works with the bonding database *disabled*. Enabling the database is what makes the peer abort (0x1208),
because the stack then tries to persist and fails.

## WORKING, measured from the host, 2026-11-17 — and the one thing still open

Performed from `lnx` (BlueZ 5.65, controller `90:DE:80:81:44:56`), which reports pairing state more plainly than a
phone. The scan had failed for an hour with `org.bluez.Error.InProgress` and a restart of the service cleared it; the
recipe that works is one `bluetoothctl` process as root, fed through a pipe:

```bash
sudo sh -c '{ printf "scan on\n"; sleep 8; printf "pair E4:0A:75:13:3E:E0\n"; sleep 16; \
              printf "info E4:0A:75:13:3E:E0\nquit\n"; } | timeout 45 bluetoothctl --timeout 40'
```

Result, with the bonding database enabled (`SL_CATALOG_BLUETOOTH_FEATURE_BUILTIN_BONDING_DATABASE_PRESENT`):

```
BlueZ                            device (module_pairing_probe)
Pairing successful               ec=1,1,1  gen=2  imp=13/12  sm=0x0/0x0
Paired: yes                      conn=1    sec=1 sev=3 (sm_bonded) handle=256
Bonded: yes
```

With the database **disabled** the same procedure gives `Paired: yes, Bonded: no` and `sm_bond=0x0E`
NOT_AVAILABLE. So the earlier Android `0x1208` was a stale bond cached by the phone, not a device defect: from a
clean host the device pairs and bonds.

### Open: the bond does not survive a reset

```
reset the board, then connect from lnx without pairing:
  Connection successful -> Connected: yes -> Connected: no
  device: sev=0x2005 (disconnected), rsn=0x1006 = HCI "PIN or Key Missing"
```

The peer offers to encrypt with the key it stored; the device has no key, so the link dies. That is the NVM3
persistence defect below, now confirmed from outside the device by a standard HCI error rather than by our own
counters.

So D2f is closed as *"pairing and bonding work"* and open as *"bonds do not persist"*. A product needs both.

## The NVM3 "defect" was my instrument lying — corrected 2026-11-17

`nvm3_readData` returns `Ecode_t`, an **error code where 0 is success**. The probe treated the return value as a byte
count, so a working read (`0`) was reported as "object not found", the probe then overwrote its own counter with 1,
and every conclusion drawn from it was wrong. Corrected, the same probe shows NVM3 persisting across resets:

```
run 1      previous=2  wrote=3
reset 1    previous=3  wrote=4      <- survived a reset
reset 2    previous=4  wrote=5
```

The lesson is the project's own rule, paid for again: a check whose *interpretation* is wrong can only certify
falsehoods. `Ecode_t` and `size_t` are both 32 bits on this target, so the compiler had nothing to object to.

## What was wrong, and what that leaves

```
the flash controller          fine: erase=0 write=0, pattern read back (module_nvm3_probe, page 0x0803E000)
SYSTEM_GetFlashPageSize        8192, which is FLASH_PAGE_SIZE for this part
NVM3 object lifecycle         fine, once read back with the right return type
.ram section                  WAS broken and is fixed (see above): the flash routines ran from flash
stack stores the bond         NOT OBSERVED: after a pairing the peer says `Bonded: yes` while the device's
                              NVM3 holds zero objects (`nvm=0` from nvm3_enumObjects)
```

So the remaining question is narrower than it has ever been: **does the stack ever write the bond?** A peer that says
"Bonded: yes" only proves its own copy. The device's NVM3 object count is the instrument that answers it, and it
needs one clean pairing on this build (a fresh flash erases the chip, NVM3 included, so `nvm=0` at boot is expected).

## Current state of a pairing attempt, and a caveat

A clean retest at the end of the session was refused with `0x1205` `SL_STATUS_BT_SMP_PAIRING_NOT_SUPPORTED`, after
the host had `remove`d its bond and the board had been reset. That is a *different* failure from the earlier
successful pairing (which reported `sm_bonded` with a handle), and it is unretested: the host may be in a repeated-
attempts state, or the reset left the SM's own NVM3 record inconsistent. The next session must start from a known
clean pair of states (erase the host bond, flash the board fresh) before drawing any conclusion from it.

## What must not be lost from this session

```
1. the PSA key ids are u32, not u64 — every extern "C" key id, plus the *mut u32 out parameter
2. psa_import_key accepts the 65-byte ECC public key (type 0x4112)
3. SL_CATALOG_BLUETOOTH_FEATURE_SM_PRESENT must stay enabled, and so must the builtin bonding database
4. .ramfunc in RAM with its load image in flash, copied by Module::take, via ramfunc.x + -T from build.rs
   (both BSP crates need the pair)
5. the host pairing recipe: one bluetoothctl as root fed through a pipe (see above)
6. NVM3 keys are 20 bits, readData returns Ecode_t, and a fresh flash erases NVM3
```

## The bond IS stored and IS loaded — the reconnect fails to find it (2026-11-17, last measurement)

The instrument that settled it is the stack's own view, not NVM3: `sl_bt_sm_get_bonding_handles` returns how many
bonds the stack believes it holds. Enumerating NVM3 from the main loop was the wrong probe twice over -- the same
handle is used by the stack from its own context, and an enumeration every millisecond returned zeros that looked
like an empty store.

```
bonding cleared                        bh=0/0
pairing from the lnx                   Pairing successful          bh=1/0   conn=1
probe-rs reset (no reflash)             --                         bh=1/0   conn=0
lnx connects WITHOUT pairing            Connected, then dropped    rsn=0x1006  PIN or Key Missing
```

`bh=1` after the reset is the proof that storage works: the bond is in flash, the stack loads it, and the peer's
keys are not the problem.

What fails is the lookup: the stack holds one bond and cannot bind it to the peer that reconnects, so it answers
`0x1006` and the link drops. That is identity -- the address the peer presents versus the address stored -- not
storage. The next instrument is `sl_bt_sm_get_bonding_details`, which returns the stored address and its type, to
compare against the address used on the reconnect.

Consequences for the product, unchanged until this closes: `enable_pairing` stays out of the dosimeter example,
because a device that pairs and cannot be reconnected is worse for the app than one that does not pair at all.

## The bond is stored, loaded, indexed under the right address — and the key is refused

`sl_bt_sm_get_bonding_details` closes the identity question. Read from the device while the host was connected:

```
«bd=56448180de90   tipo=0 (publico)   modo=1 (emparelhamento nao autenticado com cifra)   chave=16 bytes
peer=56448180de90 <-- o endereco que se ligou e' exactamente o que esta' guardado
bh=1/0            o stack tem o bond
resultado         a ligacao cai, e o ultimo evento de seguranca traz 0x1006 PIN or Key Missing»
```

So the three things that were in doubt are settled: the bond is written, it survives a reset, and it is found by the
address the peer presents. What fails is the key itself -- the host asks for encryption and the device answers that
it has no key for it, or the key it holds is not the one the host derived.

Where the next instrument goes, in the order that costs least:

1. read the stored bond's content from NVM3 and see whether a 16-byte value with the LTK's shape is actually there,
   which separates "the record was saved without its keys" from "the keys were saved and differ"
2. if the record is complete, the disagreement is in derivation: the host's LTK comes from the pairing exchange, and
   ours from whatever the stack kept, so one of the two paths is not the one that produced the other's value

A note on the instruments themselves, because they cost more than the silicon did: `conn` in the probe's live line is
a COUNT of connections, not the current state -- reading `conn=1` as "connected" sent this session after the wrong
problem twice. The record is now read together with the host's own `Connected:` line, and the two disagree only when
something is actually wrong.

## The record is there and the key is not — the defect is named

The peer stores its own side of the bond on disk (BlueZ keeps the LTK under `/var/lib/bluetooth/<ctrl>/<peer>/info`),
so the two sides can be compared without touching either stack. Hash of the host's LTK, printed to identify the value
without exposing it: `dbba0d73d56b9fdb`, 16 bytes.

```
«LTK do lnx presente nos 40960 bytes do NVM3?      NAO  (nem inteira, nem as duas metades)
endereco do peer presente?                        SIM, offset 84, como 56 44 81 80 de 90 (ordem LE)
contexto do registo                               [fmt][key][addr 6B][ff ff][CRC] e mais tres objectos»
```

So the bonding record is written, it carries the peer's address, the stack loads it after a reset, finds it by the
address the peer presents -- and the long-term key is not stored with it. The stack therefore holds a record it
cannot authenticate with, which is exactly what `0x1006 PIN or Key Missing` says: not a wrong key, an absent one.

What that rules out, after a day of chasing the wrong layer: storage (works), persistence across a reset (works),
identity lookup (works), address types (public, matches), record layout (present, with CRC). What it leaves is why
the bonding database writes a record without its key -- a question about the stack's store path, to be answered
from the vendor's bonding-database source or by an architectural decision not to depend on it.

Until then the product decision stands: `enable_pairing` stays out of the dosimeter example. A dosimeter that pairs
and then refuses to reconnect is worse for the app than one that never pairs.

## Own bonding storage: the wire is proven, the pairing is not yet

With the `external-bonding` feature on, the host archive is derived without `bondingdb.c` and the vendor's bridge
takes its place. Measured on the board, in order:

```
counters at boot                                     is=0 store=0 db_type=1 read=0
after a pairing attempt                              is=1 store=2 db_type=3 read=0
store errors                                         0        -- NVM3 accepted both pieces
sli_bt_bonding_store_data in the ELF                 b.w sli_bt_external_bonding_store_data   (the bridge)
sli_bt_bonding_get_data in the ELF                   a real prologue   -- our strong definition beat the stub
the pairing itself                                   Failed to pair: org.bluez.Error.AuthenticationFailed
```

So the storage side is reachable and works: the stack asks, our code answers, and NVM3 accepts the record. What the
counters also show is that the stack never reads the record back during the pairing (`read=0`), so the failure is in
the pairing flow and not in the storage -- which is a different question from the one this work started with, and a
smaller one: the external database changes what the stack expects of `sli_bt_bonding_alloc`, and the vendor's own
default for it answers with the signed byte at offset 112 of the record (`ldrsb.w r0, [r0, #0x70]`), which this
implementation copies. Either the stack expects a different `alloc` contract, or something else in the flow that the
builtin database satisfied is now missing.

The feature stays off by default and the builtin database stays as it was: a device that pairs inside a session is
worth more to the app than one that does not pair at all.

## Why the external database route stops where it does (2026-11-17, last measurement)

Classifying every function the bridge provides says exactly what is missing:

```
DELEGA para nos        get_database_type, alloc, store_data, is_bonded
DEVOLVE 0 (stub)       get_data, get_max_bondings, is_valid_handle
IMPLEMENTA             delete, get_details, count_bondings, find_by_address, find_by_data, resolve_address,
                       resolve_or_find_bonding, pairing_completed, set_key, set_overwrite_mode, ...
```

Three of those stubs are fatal and two were invisible until this classification: `get_max_bondings` answers **zero**, so
the security manager is told the store can hold no bonds and refuses to bond, and `is_valid_handle` answers **zero**,
so every handle is invalid. Both are now defined strongly from our side, together with `get_data`, and the linked
binary shows our prologues instead of the stubs.

The pairing still fails with `AuthenticationFailed`, and `sl_bt_sm_store_bonding_configuration` answers 0x0E
NOT_AVAILABLE with an external database, which is documented behaviour and not the cause. So the bridge is a partial
helper -- enough to route storage, not enough to run a database -- and closing this needs the remaining functions
implemented against their real semantics, which the disassembly of the internal database can give one at a time
(`get_details`, `pairing_completed`, `set_key`, `resolve_or_find_bonding` are the ones on the pairing path).

That is a bounded piece of work with a known shape, and it is where a future session should start. Until then the
feature stays off and the builtin database stays as it is.

## The bridge is the PSA-backed variant — the next session should start there

One more fact, and it changes the shape of the remaining work. The object linked as "the bridge"
(`bondingdb-stubs.c.obj`) is not a generic shim: it contains `bondingdb_psa_add_ecb_key` and calls
`psa_destroy_key`, so it is the vendor's **PSA-key-backed** bonding database. In that design the bond record — the
long-term key included — is stored as a PSA key, and PSA keys are stored by the shim in this crate.

That means the persistence gap and the pairing failure are two faces of the same thing: our `psa.rs` keeps its key
table in RAM, so the PSA database has nowhere to persist a bond, and the pairing that writes through it does not
complete. Making the key table persistent (write the slots to NVM3 on import, read them at start-up) is a smaller
and much better-understood change than implementing the remaining database API, and it is the one to try first:

1. persist the PSA slot table (import/export/destroy touch NVM3; load at init)
2. keep the `external-bonding` feature on and re-run the pairing
3. if it pairs, reset and reconnect — that is the proof the whole day was aimed at

If that does not close it, the remaining functions named above are the fallback, and the honest product decision is
the one already taken: no `enable_pairing` in the dosimeter until a reconnect works.

## External database: four defects of ours found, and the reason it still does not close

Each of these was measured, and each was ours rather than the vendor's:

```
get_database_type answered 1   the builtin database answers 1 and the external one 2; answering 1 told the stack the
                               builtin database was running while the bridge held its symbols
is_bonded answered true for    copied from the vendor's external default `(handle + 1) != 0`; the stack asked "is slot
  every handle but 0xFF        0 bonded?", was told yes, concluded a bond existed and never ran the exchange -- visible
                               as ec=0,0,0 and no crypto at all
max_bondings answered 0        told the security manager the store could hold no bonds
get_data was a bridge stub     answered success without touching the buffer
```

All four are fixed and the storage writes to NVM3 with the PSA key table now persisted across a reset. What remains is
not storage: with the external database active the device connects, our callbacks are called, `store_data` is never
invoked and the pairing exchange never starts (`ec=0,0,0`, `gen=0`). The security manager is not initiating the
exchange in this mode, which is a question about how the external database is meant to be initialised with this
stack, not about where bytes are kept.

Decision taken: the feature stays off, the builtin database stays as it is, and the product decision recorded earlier
stands -- no `enable_pairing` in the dosimeter until a reconnect works, because pairing without reconnecting is worse
for the app than not pairing.
