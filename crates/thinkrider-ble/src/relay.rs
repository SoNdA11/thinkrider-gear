//! Raw GATT traffic for the bridge: trainer notifications out, game writes in.
//!
//! Only the Cycling Power and FE-C characteristics are relayed. The vendor
//! service (`0xFD00`) is never reachable from here, so a game cannot send
//! gear commands through the bridge.

use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

use crate::uuids;

/// Characteristics whose notifications/indications are forwarded to games.
pub const RELAY_NOTIFY: [Uuid; 3] = [
    uuids::CYCLING_POWER_MEASUREMENT,
    uuids::CYCLING_POWER_CONTROL_POINT,
    uuids::FEC_NOTIFY,
];

/// Characteristics games may write to. Anything else is dropped.
pub const RELAY_WRITABLE: [Uuid; 2] = [uuids::FEC_WRITE, uuids::CYCLING_POWER_CONTROL_POINT];

const EVENT_CAPACITY: usize = 128;
const WRITE_CAPACITY: usize = 32;

/// Read-only values the virtual peripheral must serve, read from the trainer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaticValues {
    pub cycling_power_feature: Option<Vec<u8>>,
    pub sensor_location: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamEvent {
    /// Trainer connected and subscribed; carries values read on connect.
    Connected(StaticValues),
    Notification {
        characteristic: Uuid,
        value: Vec<u8>,
    },
    Disconnected,
}

/// A write a game wants applied to the trainer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamWrite {
    pub characteristic: Uuid,
    pub value: Vec<u8>,
}

/// The bridge's end of the relay.
#[derive(Debug)]
pub struct RelayLink {
    pub events: broadcast::Receiver<UpstreamEvent>,
    pub writes: mpsc::Sender<UpstreamWrite>,
}

/// The monitor's end of the relay.
#[derive(Debug)]
pub(crate) struct RelayPorts {
    pub events: broadcast::Sender<UpstreamEvent>,
    pub writes: mpsc::Receiver<UpstreamWrite>,
}

impl RelayPorts {
    pub(crate) fn new() -> (Self, RelayLink) {
        let (event_tx, event_rx) = broadcast::channel(EVENT_CAPACITY);
        let (write_tx, write_rx) = mpsc::channel(WRITE_CAPACITY);
        (
            Self {
                events: event_tx,
                writes: write_rx,
            },
            RelayLink {
                events: event_rx,
                writes: write_tx,
            },
        )
    }

    pub(crate) fn publish(&self, event: UpstreamEvent) {
        // No receiver just means the bridge is not running yet.
        let _ = self.events.send(event);
    }

    /// Drops writes queued while the trainer was away; replaying old ERG
    /// targets after a reconnect would be wrong.
    pub(crate) fn discard_stale_writes(&mut self) -> usize {
        let mut dropped = 0;
        while self.writes.try_recv().is_ok() {
            dropped += 1;
        }
        dropped
    }
}
