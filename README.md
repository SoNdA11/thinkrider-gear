# thinkrider-gear

Gear overlay for ThinkRider X2 Max + VS200 on Zwift / MyWhoosh (Windows), written in Rust.

Status: phase 1 (core) and phase 2 (overlay) done. **Phase 3 (BLE bridge)**
written, waiting for its first test on Windows. Protocol in `docs/protocol.md`.

## Layout

| Crate | Role |
|---|---|
| `crates/thinkrider-protocol` | Pure frame codec for the `0xFD00` vendor service. No I/O. Only read-only requests can be encoded. |
| `crates/thinkrider-ble` | `GearMonitor`: scan → connect → query → listen → reconnect with backoff. Publishes `TrainerStatus` on a `tokio::sync::watch` channel. |
| `crates/thinkrider-overlay` | egui/eframe window. Renders `TrainerStatus` only; repaints on change, no polling. |
| `crates/thinkrider-bridge` | Virtual trainer for the game (CPS + FE-C). Relay loop is platform-neutral and tested with a fake backend; WinRT `GattServiceProvider` backend on Windows. |
| `crates/thinkrider-gear` | Binary: wires BLE (Tokio runtime) to the overlay (main thread). |

## Run

```sh
cargo run --release                          # overlay, first trainer named "Think X…"
cargo run --release -- --console             # no window, print gears only
cargo run --release -- --address AA:BB:CC:DD:EE:FF
cargo run --release -- --anchor bottom-center --scale 1.5 --opacity 0.4
cargo run --release -- --interactive         # drag to move, Esc / right-click to close
cargo run --release -- -v                    # debug logs
```

The overlay is click-through by default, so close it with Ctrl-C in the console.
Dot colour: green = live, yellow = searching/connecting, red = no trainer
(the last gear stays on screen, dimmed).

On Linux the overlay runs through X11/XWayland on purpose: Wayland cannot keep
a window on top or place it.

Gear changes go to stdout (`Gear 5 (8%)`), logs go to stderr. Ctrl-C disconnects
cleanly, which matters because the X2 Max accepts only one central.

On Linux the adapter must be unblocked (`rfkill unblock bluetooth`) and the
ThinkRider app must not be connected to the trainer.

## Windows bridge

```powershell
cargo run --release -- --bridge -v
```

1. Turn the trainer on and make sure Windows is **not** paired with it and
   the ThinkRider app is closed (the trainer accepts one central only).
2. Start the bridge. It connects to the trainer first, then logs
   `bridge advertising Cycling Power + FE-C`.
3. In Zwift / MyWhoosh, pair the power source and the controllable trainer.
   The bridge shows up under **the PC's Bluetooth name**, not the trainer's:
   WinRT does not let apps choose the advertised name.

Only Cycling Power and FE-C traffic is relayed. Game writes to anything else,
including the gear service, are dropped.

## Develop

```sh
cargo test --workspace
cargo clippy --workspace --all-targets                                # pedantic, warnings only
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu # Windows check
```
