use tokio::sync::mpsc;
use uuid::Uuid;

use thinkrider_ble::UpstreamWrite;

use crate::{GattProfile, Result};

/// A running virtual peripheral plus the stream of writes games send to it.
pub type Started<P> = (P, mpsc::UnboundedReceiver<UpstreamWrite>);

/// Creates virtual peripherals on one platform's radio.
pub trait Backend: Send {
    type Peripheral: VirtualPeripheral;

    /// Publishes `profile` and starts advertising it.
    fn start(
        &self,
        profile: GattProfile,
    ) -> impl Future<Output = Result<Started<Self::Peripheral>>> + Send;
}

/// The game-facing side of the bridge.
pub trait VirtualPeripheral: Send + Sync {
    /// Sends a notification or indication to every subscribed game.
    fn notify(&self, characteristic: Uuid, value: &[u8])
    -> impl Future<Output = Result<()>> + Send;

    /// Stops advertising and removes the services.
    fn stop(self) -> impl Future<Output = ()> + Send
    where
        Self: Sized;
}
