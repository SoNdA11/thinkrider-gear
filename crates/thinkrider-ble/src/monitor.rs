//! Supervisor: scan → connect → run session → disconnect → back off → repeat.

use std::time::Duration;

use btleplug::api::{Central as _, CentralEvent, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt as _;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::backoff::Backoff;
use crate::device::{DeviceFilter, display_name};
use crate::error::{Error, Result, with_timeout};
use crate::relay::{RelayLink, RelayPorts, UpstreamEvent};
use crate::session::{Session, SessionEnd};
use crate::status::{LinkState, TrainerStatus};

/// Upper bound for the courtesy disconnect, so shutdown never hangs.
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Tunables for [`GearMonitor`].
#[derive(Debug, Clone)]
pub struct MonitorConfig {
    pub filter: DeviceFilter,
    /// Limit for connect and for service discovery, each.
    pub connect_timeout: Duration,
    /// How long to wait for the reply to a gear query before resending it.
    pub query_timeout: Duration,
    pub backoff: Backoff,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            filter: DeviceFilter::default(),
            connect_timeout: Duration::from_secs(15),
            query_timeout: Duration::from_secs(2),
            backoff: Backoff::default(),
        }
    }
}

/// Keeps a connection to the trainer alive and publishes its [`TrainerStatus`].
#[derive(Debug)]
pub struct GearMonitor {
    adapter: Adapter,
    config: MonitorConfig,
    status: watch::Sender<TrainerStatus>,
    relay: Option<RelayPorts>,
}

impl GearMonitor {
    /// Uses the first Bluetooth adapter of the system.
    pub async fn new(config: MonitorConfig) -> Result<Self> {
        let manager = Manager::new().await?;
        let adapter = manager
            .adapters()
            .await?
            .into_iter()
            .next()
            .ok_or(Error::NoAdapter)?;
        info!(adapter = %adapter.adapter_info().await.unwrap_or_default(), "using adapter");
        Ok(Self::with_adapter(adapter, config))
    }

    #[must_use]
    pub fn with_adapter(adapter: Adapter, config: MonitorConfig) -> Self {
        let (status, _) = watch::channel(TrainerStatus::default());
        Self {
            adapter,
            config,
            status,
            relay: None,
        }
    }

    /// Turns on raw CPS / FE-C relaying for the bridge and returns its end.
    /// Calling it again replaces the previous link.
    pub fn enable_relay(&mut self) -> RelayLink {
        let (ports, link) = RelayPorts::new();
        self.relay = Some(ports);
        link
    }

    /// A receiver that always holds the latest status.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<TrainerStatus> {
        self.status.subscribe()
    }

    /// Runs until `cancel` fires. Per-attempt errors are logged and retried;
    /// the trainer is always disconnected before this returns.
    pub async fn run(mut self, cancel: CancellationToken) {
        while !cancel.is_cancelled() {
            match self.attempt(&cancel).await {
                Ok(SessionEnd::Cancelled) => break,
                Ok(SessionEnd::Disconnected) => {
                    info!("trainer disconnected");
                    self.config.backoff.reset();
                }
                Err(e) => warn!(error = %e, "connection attempt failed"),
            }

            let delay = self.config.backoff.next_delay();
            self.set_link(LinkState::Disconnected { retry_in: delay });
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(delay) => {}
            }
        }
        info!("monitor stopped");
    }

    /// One full cycle: find, connect, run, disconnect.
    async fn attempt(&mut self, cancel: &CancellationToken) -> Result<SessionEnd> {
        self.set_link(LinkState::Scanning);
        let Some((peripheral, name)) = self.find_trainer(cancel).await? else {
            return Ok(SessionEnd::Cancelled);
        };

        info!(%name, "connecting");
        self.set_link(LinkState::Connecting { name: name.clone() });
        let relay = self.relay.is_some();
        let opened = tokio::select! {
            () = cancel.cancelled() => None,
            opened = Session::open(peripheral.clone(), &self.config, relay) => Some(opened),
        };
        let result = match opened {
            None => Ok(SessionEnd::Cancelled),
            Some(Err(e)) => Err(e),
            Some(Ok((session, statics))) => {
                info!(%name, "connected");
                self.set_link(LinkState::Connected { name });
                if let Some(ports) = &self.relay {
                    ports.publish(UpstreamEvent::Connected(statics));
                }
                let result = session
                    .run(
                        &self.adapter,
                        &self.config,
                        &self.status,
                        self.relay.as_mut(),
                        cancel,
                    )
                    .await;
                if let Some(ports) = &self.relay {
                    ports.publish(UpstreamEvent::Disconnected);
                }
                result
            }
        };

        // Free the trainer for other centrals (it accepts only one).
        if let Err(e) =
            with_timeout("disconnecting", DISCONNECT_TIMEOUT, peripheral.disconnect()).await
        {
            debug!(error = %e, "disconnect failed");
        }
        result
    }

    /// Scans until a matching peripheral shows up. `None` means cancelled.
    async fn find_trainer(
        &self,
        cancel: &CancellationToken,
    ) -> Result<Option<(Peripheral, String)>> {
        let mut events = self.adapter.events().await?;
        self.adapter.start_scan(ScanFilter::default()).await?;
        let found = self.wait_for_trainer(&mut events, cancel).await;
        if let Err(e) = self.adapter.stop_scan().await {
            debug!(error = %e, "stop_scan failed");
        }
        found
    }

    async fn wait_for_trainer(
        &self,
        events: &mut (impl futures::Stream<Item = CentralEvent> + Unpin),
        cancel: &CancellationToken,
    ) -> Result<Option<(Peripheral, String)>> {
        // A trainer left connected by a previous run never advertises again.
        for p in self.adapter.peripherals().await? {
            if p.is_connected().await.unwrap_or(false)
                && let Some(found) = self.check(&p).await
            {
                return Ok(Some(found));
            }
        }

        loop {
            tokio::select! {
                () = cancel.cancelled() => return Ok(None),
                event = events.next() => match event {
                    Some(CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id)) => {
                        let Ok(p) = self.adapter.peripheral(&id).await else { continue };
                        if let Some(found) = self.check(&p).await {
                            return Ok(Some(found));
                        }
                    }
                    Some(_) => {}
                    None => return Err(Error::EventStreamEnded),
                },
            }
        }
    }

    /// Returns the peripheral and its display name if it passes the filter.
    async fn check(&self, p: &Peripheral) -> Option<(Peripheral, String)> {
        let props = p.properties().await.ok().flatten()?;
        if !self.config.filter.matches(&props) {
            return None;
        }
        let name = display_name(&props).map_or_else(|| props.address.to_string(), str::to_owned);
        Some((p.clone(), name))
    }

    fn set_link(&self, link: LinkState) {
        self.status.send_if_modified(|s| {
            let changed = s.link != link;
            s.link = link;
            changed
        });
    }
}
