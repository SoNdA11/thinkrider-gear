//! BLE central for the `ThinkRider` X2 Max.
//!
//! [`GearMonitor`] finds the trainer, connects, queries the current gear, listens
//! for gear pushes on `0xFD09` and reconnects on its own when the link drops.
//! Consumers (CLI, overlay, bridge) observe a [`TrainerStatus`] through a
//! `tokio::sync::watch` channel, so they always see the latest state and never
//! block the BLE task.

mod backoff;
mod device;
mod error;
mod monitor;
mod relay;
mod session;
mod status;
pub mod uuids;

pub use backoff::Backoff;
pub use btleplug::api::BDAddr;
pub use device::DeviceFilter;
pub use error::{Error, Result};
pub use monitor::{GearMonitor, MonitorConfig};
pub use relay::{
    RELAY_NOTIFY, RELAY_WRITABLE, RelayLink, StaticValues, UpstreamEvent, UpstreamWrite,
};
pub use status::{LinkState, TrainerStatus};
pub use thinkrider_protocol as protocol;
