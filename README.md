# thinkrider-gear

Gear overlay for ThinkRider X2 Max + VS200 on Zwift / MyWhoosh (Windows), written in Rust.

Status: **phase 1 (core)** done: connect, query the gear, listen for shifts,
auto-reconnect, print the gear. Protocol in `docs/protocol.md`.

## Layout

| Crate | Role |
|---|---|
| `crates/thinkrider-protocol` | Pure frame codec for the `0xFD00` vendor service. No I/O. Only read-only requests can be encoded. |
| `crates/thinkrider-ble` | `GearMonitor`: scan → connect → query → listen → reconnect with backoff. Publishes `TrainerStatus` on a `tokio::sync::watch` channel. |
| `crates/thinkrider-gear` | CLI binary (later also the overlay and the bridge). |

## Run

```sh
cargo run --release                          # first trainer named "Think X…"
cargo run --release -- --address AA:BB:CC:DD:EE:FF
cargo run --release -- -v                    # debug logs
```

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
