# Reverse-engineering helper for the ThinkRider X2 Max (bleak). See docs/protocol.md.
import asyncio, sys
from bleak import BleakClient
ADDR = sys.argv[1]
async def main():
    async with BleakClient(ADDR, timeout=20) as c:
        for s in c.services:
            print("SERVICE", s.uuid, s.description)
            for ch in s.characteristics:
                val = ""
                if "read" in ch.properties:
                    try: val = (await c.read_gatt_char(ch)).hex(" ")
                    except Exception as e: val = f"<{e}>"
                print("   CHAR", ch.uuid, ch.properties, val)
                for d in ch.descriptors: print("      DESC", d.uuid)
asyncio.run(main())
