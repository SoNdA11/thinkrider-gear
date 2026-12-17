# ThinkRider X2 Max + VS200: gear protocol

Decoded on 2026-12-16 by listening to the trainer from a Linux PC (bleak) and
confirmed against the decompiled ThinkRider Tools app
(`com.zhixingpai.thinkridertools`, OneCoder SDK `com.onecoder.oneblekit`).

Hardware tested: trainer `Think X211-0030464` (X2 Max, firmware V1.1.5,
manufacturer "ThinkRider"), shifter `Think VS01-0014076` (VS200) bound to the
trainer in the ThinkRider app.

## Key facts

- **The trainer does the shifting.** The VS200 talks to the X2 Max, which applies
  the resistance change and keeps the current gear. Apps only read the gear.
- **One BLE central at a time.** When a phone/PC is connected, the X2 Max stops
  advertising and nobody else can find it. Confirmed live.
- **No FTMS.** The trainer exposes no `0x1826` service. Games control it through
  ANT+ FE-C over BLE (`6E40FEC1-…`) or Cycling Power.

## GATT table

| Service | Characteristic | Props | Role |
|---|---|---|---|
| `0x1818` Cycling Power | `0x2A63` | notify | power + crank data |
| | `0x2A65`, `0x2A5D` | read | CP feature / sensor location |
| | `0x2A66` | write, indicate | CP control point |
| `6E40FEC1-B5A3-F393-E0A9-E50E24DCCA9E` FE-C | `…FEC2` | notify | ANT+ FE-C pages (0x10, 0x19, 0x50, 0x51) |
| | `…FEC3` | write | FE-C control (resistance, target power, track) |
| `0xFD00` vendor (OneCoder) | `0xFD09` | notify | **command replies, gear push** |
| | `0xFD0A` | write w/o response | **commands ("get" type)** |
| | `0xFD19` | notify | common notify (silent in tests) |
| | `0xFD1A` | write w/o response | common write |
| `0xFFF0` vendor | `0xFFF4` | notify | 10-byte status, sum-checked |
| | `0xFFF1` | write | vendor |
| `0x180A` Device Info | | read | "ThinkRider", V1.1.5 |

All 16-bit UUIDs use base `0000xxxx-0000-1000-8000-00805f9b34fb`.

## Gear frames

### Query current gear (write to `0xFD0A`)

```text
a5 04 17 c0
│  │  │  └─ checksum = (a5 + 04 + 17) & 0xFF
│  │  └──── command 0x17 = get gear ratio
│  └─────── frame length (4)
└────────── request header
```

Source: `OBKCmdCycTrainer.getGearRatio()`. It is a read-only query; it does not
change resistance.

### Gear reply / push (notify on `0xFD09`)

```text
d9 06 17 RR GG CS
│  │  │  │  │  └─ checksum = sum(bytes 0..4) & 0xFF
│  │  │  │  └──── current gear, SIGNED byte (… 0, -1 below gear 1)
│  │  │  └─────── shift interval in % (5, 8 or 12)
│  │  └────────── command 0x17
│  └───────────── frame length (6)
└──────────────── reply header
```

**Gears go below 1.** Shifting down from gear 1 gives 0, then -1 (`0xFF`), …
Confirmed live: 4→3→2→1→0→-1→0→1…→5. Always decode the byte as `int8`.

Sent as the reply to the query **and pushed on every VS200 shift** with no
setup. Nothing is sent on subscribe, so query once after subscribing to know
the gear before the first shift.

Live examples:

```text
→ FD0A  a5 04 17 c0
← FD09  d9 06 17 05 01 fc      interval 5%, gear 1
← FD09  d9 06 17 08 05 03      interval 8%, gear 5 (pushed on shift)
```

Parser source: `OBKProtocolCycTrainer` (`i4 == 217 && i5 == 23`).

### Other commands in the same family (not used yet)

- `a5 05 16 NN CS` – set gear ratio / shift interval to NN (5, 8, 12). Reply `d9 .. 16 OK ..`.
  **Changes trainer behaviour — do not send while riding.**
- `d9 .. 18`, `d9 .. 19` – pairing info; `d9 .. 14`, `d9 .. 15` – Wi-Fi info.

## Captures

`docs/captures/shift-up-down.log`: 100 s of every notify while shifting
1→5→1→8→3. Format `<seconds> <char> <bytes>`.
