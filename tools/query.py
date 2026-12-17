# Reverse-engineering helper for the ThinkRider X2 Max (bleak). See docs/protocol.md.
import asyncio, sys
from bleak import BleakClient
ADDR = sys.argv[1]
async def main():
    async with BleakClient(ADDR, timeout=20) as c:
        got = asyncio.Event()
        def cb(_, d):
            print("fd09", d.hex(" "))
            if len(d) >= 6 and d[0] == 0xD9 and d[2] == 0x17:
                print(f"shift interval={d[3]}%  current gear={d[4]}")
                got.set()
        await c.start_notify("0000fd09-0000-1000-8000-00805f9b34fb", cb)
        await c.write_gatt_char("0000fd0a-0000-1000-8000-00805f9b34fb", bytes([0xA5,0x04,0x17,0xC0]), response=False)
        try: await asyncio.wait_for(got.wait(), 5)
        except asyncio.TimeoutError: print("no answer")
asyncio.run(main())
