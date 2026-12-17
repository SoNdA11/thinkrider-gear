use std::time::Duration;

use thiserror::Error;
use uuid::Uuid;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("no Bluetooth adapter found")]
    NoAdapter,
    #[error("Bluetooth error: {0}")]
    Ble(#[from] btleplug::Error),
    #[error("timed out after {after:?} while {during}")]
    Timeout {
        during: &'static str,
        after: Duration,
    },
    #[error("characteristic {0} not found (is this a ThinkRider X2 Max?)")]
    MissingCharacteristic(Uuid),
    #[error("adapter event stream ended")]
    EventStreamEnded,
}

/// Runs `fut` with a deadline, mapping expiry to [`Error::Timeout`].
pub(crate) async fn with_timeout<T, E>(
    during: &'static str,
    after: Duration,
    fut: impl Future<Output = Result<T, E>>,
) -> Result<T>
where
    Error: From<E>,
{
    match tokio::time::timeout(after, fut).await {
        Ok(result) => result.map_err(Error::from),
        Err(_) => Err(Error::Timeout { during, after }),
    }
}
