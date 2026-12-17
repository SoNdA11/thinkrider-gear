# Reverse-engineering helper for the ThinkRider X2 Max (bleak). See docs/protocol.md.
import asyncio, sys, time
from bleak import BleakClient
ADDR, SECS = sys.argv[1], float(sys.argv[2])
NOTIFY = ["00002a63","6e40fec2","0000fd19","0000fd09","0000fff4"]
t0 = time.time()
last = {}
async def main():
    async with BleakClient(ADDR, timeout=20) as c:
        for s in c.services:
            for ch in s.characteristics:
                if any(ch.uuid.startswith(n) for n in NOTIFY):
                    u = ch.uuid[4:8]
                    def cb(_, data, u=u):
                        h = data.hex(" ")
                        # print power only on change to reduce noise
                        if u == "2a63" and last.get(u) == h[6:]: return
                        last[u] = h[6:]
                        print(f"{time.time()-t0:7.2f} {u} {h}", flush=True)
                    try:
                        await c.start_notify(ch, cb); print("subscribed", u, flush=True)
                    except Exception as e: print("fail", u, e, flush=True)
        await asyncio.sleep(SECS)
asyncio.run(main())
