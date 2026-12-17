//! One connection to the trainer, from GATT setup to disconnect.

use std::collections::HashMap;
use std::time::Duration;

use btleplug::api::{
    Central as _, CentralEvent, CharPropFlags, Characteristic, Peripheral as _, WriteType,
};
use btleplug::platform::{Adapter, Peripheral};
use futures::StreamExt as _;
use thinkrider_protocol::{Reply, Request};
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep_until};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::error::{Error, Result, with_timeout};
use crate::monitor::MonitorConfig;
use crate::relay::{
    RELAY_NOTIFY, RELAY_WRITABLE, RelayPorts, StaticValues, UpstreamEvent, UpstreamWrite,
};
use crate::status::TrainerStatus;
use crate::uuids;

/// How many times the gear query is sent before giving up and waiting for a push.
const MAX_QUERY_ATTEMPTS: u32 = 3;
/// Fallback liveness check, for backends that miss disconnect events.
const LIVENESS_PERIOD: Duration = Duration::from_secs(5);

/// Why [`Session::run`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionEnd {
    Disconnected,
    Cancelled,
}

pub(crate) struct Session {
    peripheral: Peripheral,
    command: Characteristic,
    notify: Characteristic,
    /// Characteristics games may write, present only when relaying.
    relay_writable: HashMap<Uuid, Characteristic>,
}

impl Session {
    /// Connects, discovers services and subscribes to `0xFD09` (and to the
    /// relayed characteristics when `relay` is set).
    ///
    /// The caller owns cleanup: on error it must still call `disconnect` on the
    /// peripheral, because the X2 Max accepts only one central.
    pub(crate) async fn open(
        peripheral: Peripheral,
        config: &MonitorConfig,
        relay: bool,
    ) -> Result<(Self, StaticValues)> {
        with_timeout("connecting", config.connect_timeout, peripheral.connect()).await?;
        with_timeout(
            "discovering services",
            config.connect_timeout,
            peripheral.discover_services(),
        )
        .await?;

        let chars: HashMap<Uuid, Characteristic> = peripheral
            .characteristics()
            .into_iter()
            .map(|c| (c.uuid, c))
            .collect();
        let require = |uuid| {
            chars
                .get(&uuid)
                .cloned()
                .ok_or(Error::MissingCharacteristic(uuid))
        };
        let command = require(uuids::VENDOR_COMMAND)?;
        let notify = require(uuids::VENDOR_NOTIFY)?;
        peripheral.subscribe(&notify).await?;

        let mut statics = StaticValues::default();
        let mut relay_writable = HashMap::new();
        if relay {
            for uuid in RELAY_NOTIFY {
                if let Some(c) = chars.get(&uuid) {
                    peripheral.subscribe(c).await?;
                } else {
                    warn!(%uuid, "trainer lacks relayed characteristic");
                }
            }
            for uuid in RELAY_WRITABLE {
                if let Some(c) = chars.get(&uuid) {
                    relay_writable.insert(uuid, c.clone());
                }
            }
            let read = async |uuid| match chars.get(&uuid) {
                Some(c) => peripheral.read(c).await.ok(),
                None => None,
            };
            statics.cycling_power_feature = read(uuids::CYCLING_POWER_FEATURE).await;
            statics.sensor_location = read(uuids::SENSOR_LOCATION).await;
        }

        Ok((
            Self {
                peripheral,
                command,
                notify,
                relay_writable,
            },
            statics,
        ))
    }

    /// Queries the gear, then forwards every notification (gear into `status`,
    /// relayed ones into `relay`) until the link drops or `cancel` fires.
    pub(crate) async fn run(
        &self,
        adapter: &Adapter,
        config: &MonitorConfig,
        status: &watch::Sender<TrainerStatus>,
        mut relay: Option<&mut RelayPorts>,
        cancel: &CancellationToken,
    ) -> Result<SessionEnd> {
        // Open both streams before the first write so no reply can be missed.
        let mut notifications = self.peripheral.notifications().await?;
        let mut events = adapter.events().await?;
        let id = self.peripheral.id();

        if let Some(ports) = relay.as_deref_mut() {
            let dropped = ports.discard_stale_writes();
            if dropped > 0 {
                debug!(dropped, "discarded writes queued while disconnected");
            }
        }

        // The trainer sends nothing on subscribe, so ask once to learn the gear
        // before the first shift. Retry a few times in case the write is lost.
        self.query_gear().await?;
        let mut query_attempts = 1;
        let mut query_deadline = Some(Instant::now() + config.query_timeout);

        let mut liveness = interval(LIVENESS_PERIOD);
        liveness.set_missed_tick_behavior(MissedTickBehavior::Delay);
        liveness.tick().await;

        loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => return Ok(SessionEnd::Cancelled),

                notification = notifications.next() => {
                    let Some(n) = notification else {
                        return Ok(SessionEnd::Disconnected);
                    };
                    if n.uuid == self.notify.uuid {
                        if handle_reply(&n.value, status) {
                            query_deadline = None;
                        }
                    } else if let Some(ports) = relay.as_deref() {
                        ports.publish(UpstreamEvent::Notification {
                            characteristic: n.uuid,
                            value: n.value,
                        });
                    }
                }

                Some(write) = next_write(relay.as_deref_mut()) => {
                    self.forward_write(write).await?;
                }

                event = events.next() => match event {
                    Some(CentralEvent::DeviceDisconnected(gone)) if gone == id => {
                        return Ok(SessionEnd::Disconnected);
                    }
                    Some(_) => {}
                    None => return Err(Error::EventStreamEnded),
                },

                () = sleep_until(query_deadline.unwrap_or_else(Instant::now)),
                    if query_deadline.is_some() =>
                {
                    if query_attempts < MAX_QUERY_ATTEMPTS {
                        query_attempts += 1;
                        debug!(attempt = query_attempts, "no gear reply yet, querying again");
                        self.query_gear().await?;
                        query_deadline = Some(Instant::now() + config.query_timeout);
                    } else {
                        warn!("trainer did not answer the gear query; waiting for the next shift");
                        query_deadline = None;
                    }
                }

                _ = liveness.tick() => {
                    if !self.peripheral.is_connected().await.unwrap_or(false) {
                        return Ok(SessionEnd::Disconnected);
                    }
                }
            }
        }
    }

    async fn query_gear(&self) -> Result<()> {
        self.peripheral
            .write(
                &self.command,
                &Request::GetGear.encode(),
                WriteType::WithoutResponse,
            )
            .await?;
        Ok(())
    }

    /// Writes a game command to the trainer. Only allow-listed characteristics
    /// are reachable; everything else is dropped with a warning.
    async fn forward_write(&self, write: UpstreamWrite) -> Result<()> {
        let Some(c) = self.relay_writable.get(&write.characteristic) else {
            warn!(uuid = %write.characteristic, "dropping write to non-relayed characteristic");
            return Ok(());
        };
        // Without-response is faster, which matters for ERG; use it when allowed.
        let kind = if c.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) {
            WriteType::WithoutResponse
        } else {
            WriteType::WithResponse
        };
        debug!(uuid = %c.uuid, value = ?write.value, "forwarding write");
        self.peripheral.write(c, &write.value, kind).await?;
        Ok(())
    }
}

/// Next queued game write, or never when not relaying.
async fn next_write(relay: Option<&mut RelayPorts>) -> Option<UpstreamWrite> {
    match relay {
        Some(ports) => ports.writes.recv().await,
        None => std::future::pending().await,
    }
}

/// Decodes one `0xFD09` notification. Returns true if it carried a gear.
fn handle_reply(bytes: &[u8], status: &watch::Sender<TrainerStatus>) -> bool {
    match Reply::parse(bytes) {
        Ok(Reply::Gear(reading)) => {
            let changed = status.send_if_modified(|s| {
                let changed = s.gear != Some(reading);
                s.gear = Some(reading);
                changed
            });
            if changed {
                info!(
                    gear = reading.gear.get(),
                    interval = reading.shift_interval_pct,
                    "gear"
                );
            }
            true
        }
        Ok(Reply::Other { command, payload }) => {
            debug!(command, ?payload, "unhandled reply");
            false
        }
        Err(e) => {
            warn!(error = %e, bytes = ?bytes, "bad frame on FD09");
            false
        }
    }
}
