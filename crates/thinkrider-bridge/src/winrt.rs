//! Windows backend: one `GattServiceProvider` per service (`WinRT`).

use std::collections::HashMap;

use thinkrider_ble::UpstreamWrite;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use uuid::Uuid;
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristicProperties, GattLocalCharacteristic, GattLocalCharacteristicParameters,
    GattProtectionLevel, GattServiceProvider,
    GattServiceProviderAdvertisementStatusChangedEventArgs,
    GattServiceProviderAdvertisingParameters, GattWriteOption, GattWriteRequestedEventArgs,
};
use windows::Devices::Bluetooth::{BluetoothAdapter, BluetoothError};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};
use windows::core::GUID;

use crate::{
    Backend, Error, GattProfile, LocalCharacteristic, Props, Result, Started, VirtualPeripheral,
};

#[derive(Debug, Default)]
pub struct WinRtBackend;

#[derive(Debug)]
pub struct WinRtPeripheral {
    providers: Vec<GattServiceProvider>,
    characteristics: HashMap<Uuid, GattLocalCharacteristic>,
}

impl Backend for WinRtBackend {
    type Peripheral = WinRtPeripheral;

    async fn start(&self, profile: GattProfile) -> Result<Started<WinRtPeripheral>> {
        let adapter = BluetoothAdapter::GetDefaultAsync()?.await?;
        if !adapter.IsPeripheralRoleSupported()? {
            return Err(Error::PeripheralRoleUnsupported);
        }

        let (tx, rx) = mpsc::unbounded_channel();
        let mut providers = Vec::new();
        let mut characteristics = HashMap::new();

        for service in &profile.services {
            let created = GattServiceProvider::CreateAsync(guid(service.uuid))?.await?;
            check(created.Error()?, "creating service")?;
            let provider = created.ServiceProvider()?;
            let local = provider.Service()?;

            for spec in &service.characteristics {
                let params = GattLocalCharacteristicParameters::new()?;
                params.SetCharacteristicProperties(win_props(spec.props))?;
                params.SetReadProtectionLevel(GattProtectionLevel::Plain)?;
                params.SetWriteProtectionLevel(GattProtectionLevel::Plain)?;
                if let Some(value) = &spec.static_value {
                    params.SetStaticValue(&to_buffer(value)?)?;
                }
                let made = local
                    .CreateCharacteristicAsync(guid(spec.uuid), &params)?
                    .await?;
                check(made.Error()?, "creating characteristic")?;
                let characteristic = made.Characteristic()?;
                if spec.props.is_writable() {
                    on_write(&characteristic, spec, tx.clone())?;
                }
                characteristics.insert(spec.uuid, characteristic);
            }

            let service_uuid = service.uuid;
            provider.AdvertisementStatusChanged(&TypedEventHandler::<
                GattServiceProvider,
                GattServiceProviderAdvertisementStatusChangedEventArgs,
            >::new(move |_, args| {
                if let Ok(args) = args.ok() {
                    info!(service = %service_uuid, status = ?args.Status()?, "advertisement status");
                }
                Ok(())
            }))?;

            let adv = GattServiceProviderAdvertisingParameters::new()?;
            adv.SetIsConnectable(true)?;
            adv.SetIsDiscoverable(true)?;
            provider.StartAdvertisingWithParameters(&adv)?;
            providers.push(provider);
        }

        Ok((
            WinRtPeripheral {
                providers,
                characteristics,
            },
            rx,
        ))
    }
}

impl VirtualPeripheral for WinRtPeripheral {
    async fn notify(&self, characteristic: Uuid, value: &[u8]) -> Result<()> {
        let Some(local) = self.characteristics.get(&characteristic) else {
            return Ok(());
        };
        // Skip the round trip when no game listens yet.
        if local.SubscribedClients()?.Size()? == 0 {
            return Ok(());
        }
        // IBuffer is not Send, so it must be dropped before the await.
        let pending = local.NotifyValueAsync(&to_buffer(value)?)?;
        pending.await?;
        Ok(())
    }

    async fn stop(self) {
        for provider in self.providers {
            if let Err(e) = provider.StopAdvertising() {
                debug!(error = %e, "StopAdvertising failed");
            }
        }
    }
}

/// Answers the write at once (keeps ERG latency low) and queues it for the trainer.
fn on_write(
    characteristic: &GattLocalCharacteristic,
    spec: &LocalCharacteristic,
    tx: mpsc::UnboundedSender<UpstreamWrite>,
) -> Result<()> {
    let uuid = spec.uuid;
    characteristic.WriteRequested(&TypedEventHandler::<
        GattLocalCharacteristic,
        GattWriteRequestedEventArgs,
    >::new(move |_, args| {
        let args = args.ok()?;
        let deferral = args.GetDeferral()?;
        let request = args.GetRequestAsync()?.join()?;
        let value = from_buffer(&request.Value()?)?;
        if request.Option()? == GattWriteOption::WriteWithResponse {
            request.Respond()?;
        }
        deferral.Complete()?;
        if tx
            .send(UpstreamWrite {
                characteristic: uuid,
                value,
            })
            .is_err()
        {
            warn!(%uuid, "bridge gone; dropping game write");
        }
        Ok(())
    }))?;
    Ok(())
}

fn check(status: BluetoothError, during: &'static str) -> Result<()> {
    if status == BluetoothError::Success {
        Ok(())
    } else {
        Err(Error::Platform {
            during,
            reason: format!("{status:?}"),
        })
    }
}

fn guid(uuid: Uuid) -> GUID {
    GUID::from_u128(uuid.as_u128())
}

fn win_props(props: Props) -> GattCharacteristicProperties {
    let mut out = GattCharacteristicProperties::None;
    for (ours, theirs) in [
        (Props::READ, GattCharacteristicProperties::Read),
        (Props::WRITE, GattCharacteristicProperties::Write),
        (
            Props::WRITE_WITHOUT_RESPONSE,
            GattCharacteristicProperties::WriteWithoutResponse,
        ),
        (Props::NOTIFY, GattCharacteristicProperties::Notify),
        (Props::INDICATE, GattCharacteristicProperties::Indicate),
    ] {
        if props.contains(ours) {
            out |= theirs;
        }
    }
    out
}

fn to_buffer(bytes: &[u8]) -> Result<IBuffer> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(bytes)?;
    Ok(writer.DetachBuffer()?)
}

fn from_buffer(buffer: &IBuffer) -> windows::core::Result<Vec<u8>> {
    let reader = DataReader::FromBuffer(buffer)?;
    let mut bytes = vec![0; reader.UnconsumedBufferLength()? as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}
