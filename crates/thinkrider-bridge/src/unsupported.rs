//! Stand-in backend for platforms without a peripheral implementation.

use uuid::Uuid;

use crate::{Backend, Error, GattProfile, Result, Started, VirtualPeripheral};

#[derive(Debug, Default)]
pub struct UnsupportedBackend;

#[derive(Debug)]
pub enum NoPeripheral {}

impl Backend for UnsupportedBackend {
    type Peripheral = NoPeripheral;

    async fn start(&self, _profile: GattProfile) -> Result<Started<NoPeripheral>> {
        Err(Error::Unsupported)
    }
}

impl VirtualPeripheral for NoPeripheral {
    async fn notify(&self, _characteristic: Uuid, _value: &[u8]) -> Result<()> {
        match *self {}
    }

    async fn stop(self) {
        match self {}
    }
}
