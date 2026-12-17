# Reverse-engineering helper for the ThinkRider X2 Max (bleak). See docs/protocol.md.
import asyncio
from bleak import BleakScanner
async def main():
    d = await BleakScanner.discover(timeout=8, return_adv=True)
    for addr,(dev,adv) in d.items():
        if adv.local_name: print(addr, adv.local_name, adv.rssi, adv.service_uuids)
asyncio.run(main())
