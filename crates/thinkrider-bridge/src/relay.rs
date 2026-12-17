//! The bridge loop: trainer notifications → game, game writes → trainer.

use thinkrider_ble::{RELAY_WRITABLE, RelayLink, StaticValues, UpstreamEvent, UpstreamWrite};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc::{self, error::TrySendError};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::{Backend, Error, GattProfile, Result, VirtualPeripheral};

/// Runs the bridge until `cancel` fires or the trainer side goes away.
///
/// Advertising starts only after the first trainer connection, because the
/// virtual peripheral serves values read from the real one.
pub async fn run<B: Backend>(
    backend: B,
    mut link: RelayLink,
    cancel: CancellationToken,
) -> Result<()> {
    let Some(statics) = wait_for_trainer(&mut link, &cancel).await else {
        return Ok(());
    };

    let (peripheral, mut writes) = backend.start(GattProfile::trainer(&statics)).await?;
    info!("bridge advertising Cycling Power + FE-C; pair the game with it");

    let result = loop {
        tokio::select! {
            biased;
            () = cancel.cancelled() => break Ok(()),

            write = writes.recv() => match write {
                Some(write) => forward_write(&link.writes, write),
                None => break Err(Error::BackendClosed),
            },

            event = link.events.recv() => match event {
                Ok(UpstreamEvent::Notification { characteristic, value }) => {
                    if let Err(e) = peripheral.notify(characteristic, &value).await {
                        debug!(error = %e, %characteristic, "notify failed");
                    }
                }
                Ok(UpstreamEvent::Connected(_)) => info!("trainer back, relaying again"),
                Ok(UpstreamEvent::Disconnected) => {
                    warn!("trainer lost; the game gets no data until it reconnects");
                }
                Err(RecvError::Lagged(n)) => warn!(skipped = n, "bridge fell behind"),
                Err(RecvError::Closed) => break Ok(()),
            },
        }
    };

    peripheral.stop().await;
    info!("bridge stopped");
    result
}

async fn wait_for_trainer(
    link: &mut RelayLink,
    cancel: &CancellationToken,
) -> Option<StaticValues> {
    loop {
        tokio::select! {
            () = cancel.cancelled() => return None,
            event = link.events.recv() => match event {
                Ok(UpstreamEvent::Connected(statics)) => return Some(statics),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            },
        }
    }
}

/// Never blocks: a full queue means the trainer is gone, and an old ERG
/// target is worse than none.
fn forward_write(upstream: &mpsc::Sender<UpstreamWrite>, write: UpstreamWrite) {
    if !RELAY_WRITABLE.contains(&write.characteristic) {
        warn!(uuid = %write.characteristic, "game wrote to a non-relayed characteristic");
        return;
    }
    match upstream.try_send(write) {
        Ok(()) => {}
        Err(TrySendError::Full(w)) => {
            warn!(uuid = %w.characteristic, "trainer write queue full, dropping");
        }
        Err(TrySendError::Closed(_)) => debug!("trainer side closed"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use thinkrider_ble::uuids;
    use tokio::sync::{broadcast, mpsc};
    use uuid::Uuid;

    use super::*;
    use crate::Started;

    type Log = Arc<Mutex<Vec<(Uuid, Vec<u8>)>>>;

    /// Records notifications and lets the test inject game writes.
    struct FakeBackend {
        notified: Log,
        game_writes: Mutex<Option<mpsc::UnboundedReceiver<UpstreamWrite>>>,
    }

    struct FakePeripheral(Log);

    impl Backend for FakeBackend {
        type Peripheral = FakePeripheral;

        async fn start(&self, _profile: GattProfile) -> Result<Started<FakePeripheral>> {
            let rx = self.game_writes.lock().unwrap().take().unwrap();
            Ok((FakePeripheral(self.notified.clone()), rx))
        }
    }

    impl VirtualPeripheral for FakePeripheral {
        async fn notify(&self, characteristic: Uuid, value: &[u8]) -> Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((characteristic, value.to_vec()));
            Ok(())
        }

        async fn stop(self) {}
    }

    struct Harness {
        events: broadcast::Sender<UpstreamEvent>,
        upstream_writes: mpsc::Receiver<UpstreamWrite>,
        game: mpsc::UnboundedSender<UpstreamWrite>,
        notified: Log,
        cancel: CancellationToken,
        task: tokio::task::JoinHandle<Result<()>>,
    }

    fn start_bridge() -> Harness {
        let (events, events_rx) = broadcast::channel(16);
        let (writes_tx, upstream_writes) = mpsc::channel(4);
        let (game, game_rx) = mpsc::unbounded_channel();
        let notified = Log::default();
        let backend = FakeBackend {
            notified: notified.clone(),
            game_writes: Mutex::new(Some(game_rx)),
        };
        let link = RelayLink {
            events: events_rx,
            writes: writes_tx,
        };
        let cancel = CancellationToken::new();
        let task = tokio::spawn(run(backend, link, cancel.clone()));
        Harness {
            events,
            upstream_writes,
            game,
            notified,
            cancel,
            task,
        }
    }

    async fn settle() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    #[tokio::test]
    async fn relays_both_directions() {
        let mut h = start_bridge();
        h.events
            .send(UpstreamEvent::Connected(StaticValues::default()))
            .unwrap();
        settle().await;

        h.events
            .send(UpstreamEvent::Notification {
                characteristic: uuids::FEC_NOTIFY,
                value: vec![0xA4, 0x09],
            })
            .unwrap();
        h.game
            .send(UpstreamWrite {
                characteristic: uuids::FEC_WRITE,
                value: vec![0xA4, 0x09, 0x4F],
            })
            .unwrap();

        let forwarded = tokio::time::timeout(Duration::from_secs(1), h.upstream_writes.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(forwarded.characteristic, uuids::FEC_WRITE);
        settle().await;
        assert_eq!(
            *h.notified.lock().unwrap(),
            [(uuids::FEC_NOTIFY, vec![0xA4, 0x09])]
        );

        h.cancel.cancel();
        h.task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn never_forwards_vendor_writes() {
        let mut h = start_bridge();
        h.events
            .send(UpstreamEvent::Connected(StaticValues::default()))
            .unwrap();
        settle().await;
        h.game
            .send(UpstreamWrite {
                characteristic: uuids::VENDOR_COMMAND,
                value: vec![0xA5, 0x05, 0x16, 0x08, 0xC8],
            })
            .unwrap();
        settle().await;
        assert!(h.upstream_writes.try_recv().is_err());
        h.cancel.cancel();
        h.task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn does_not_advertise_before_trainer() {
        let h = start_bridge();
        h.events
            .send(UpstreamEvent::Notification {
                characteristic: uuids::FEC_NOTIFY,
                value: vec![1],
            })
            .unwrap();
        settle().await;
        assert!(h.notified.lock().unwrap().is_empty());
        h.cancel.cancel();
        h.task.await.unwrap().unwrap();
    }
}
