#!/usr/bin/env python3
"""The smallest possible BLE check: scan everything, print what is there, connect to ours, read.

No filter, no assertions, no retries. Every line it prints is a fact from the adapter. Once this shows the device and
reads a value, the checks go back in — the other way round produced a test that failed for its own reasons.

    sudo /tmp/blevenv/bin/python ble_minimo.py
"""

import asyncio

from bleak import BleakClient, BleakScanner

CHAR_RMS = "e1d0e001-0000-4000-8000-00805f9b34fb"
CHAR_BANDS = "e1d0e002-0000-4000-8000-00805f9b34fb"
CHAR_STATUS = "e1d0e003-0000-4000-8000-00805f9b34fb"


async def main() -> None:
    print("== everything the adapter sees in 8 s")
    seen = await BleakScanner.discover(timeout=8.0, return_adv=True)
    for address, (device, advertisement) in seen.items():
        print(f"  {address}  name={device.name!r}  rssi={advertisement.rssi}  uuids={advertisement.service_uuids}")

    target = None
    for address, (device, _) in seen.items():
        if device.name and "xiao" in device.name.lower():
            target = device
            break

    if target is None:
        print("\n== no device with 'xiao' in its name appeared")
        return

    print(f"\n== connecting to {target.name} {target.address}")
    async with BleakClient(target) as client:
        print("  connected:", client.is_connected)
        for name, uuid in (("rms", CHAR_RMS), ("bands", CHAR_BANDS), ("status", CHAR_STATUS)):
            try:
                value = await client.read_gatt_char(uuid)
                print(f"  {name:6s}: {bytes(value).hex(' ')}")
            except Exception as e:  # noqa: BLE001
                print(f"  {name:6s}: ERROR {e!r}")


if __name__ == "__main__":
    asyncio.run(main())
