# thinkrider-gear

Gear overlay for ThinkRider X2 Max + VS200 on Zwift / MyWhoosh (Windows), written in Rust.

Status: **phase 1 (core)** done; **phase 2 (overlay)** in test: always-on-top,
transparent, click-through window showing the gear. Phase 3 (BLE bridge) next. Protocol in `docs/protocol.md`.

## Layout

| Crate | Role |
|---|---|
| `crates/thinkrider-protocol` | Pure frame codec for the `0xFD00` vendor service. No I/O. Only read-only requests can be encoded. |
| `crates/thinkrider-ble` | `GearMonitor`: scan → connect → query → listen → reconnect with backoff. Publishes `TrainerStatus` on a `tokio::sync::watch` channel. |
| `crates/thinkrider-overlay` | egui/eframe window. Renders `TrainerStatus` only; repaints on change, no polling. |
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

## Develop

```sh
cargo test --workspace
cargo clippy --workspace --all-targets                                # pedantic, warnings only
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu # Windows check
```
