//! Platform-neutral description of the GATT table the virtual trainer serves.

use std::ops::BitOr;

use thinkrider_ble::{StaticValues, uuids};
use uuid::Uuid;

/// Cycling Power Feature when the trainer's value could not be read: none.
const FALLBACK_CP_FEATURE: [u8; 4] = [0, 0, 0, 0];
/// Sensor Location when the trainer's value could not be read: rear hub.
const FALLBACK_SENSOR_LOCATION: [u8; 1] = [0x0D];

/// Characteristic properties, as a small bit set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Props(u8);

impl Props {
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const WRITE_WITHOUT_RESPONSE: Self = Self(1 << 2);
    pub const NOTIFY: Self = Self(1 << 3);
    pub const INDICATE: Self = Self(1 << 4);

    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub fn is_writable(self) -> bool {
        self.contains(Self::WRITE) || self.contains(Self::WRITE_WITHOUT_RESPONSE)
    }
}

impl BitOr for Props {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalCharacteristic {
    pub uuid: Uuid,
    pub props: Props,
    /// Served by the platform for reads; `None` for notify/write-only ones.
    pub static_value: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalService {
    pub uuid: Uuid,
    pub characteristics: Vec<LocalCharacteristic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GattProfile {
    pub services: Vec<LocalService>,
}

impl GattProfile {
    /// Mirrors the X2 Max: Cycling Power plus FE-C over BLE.
    #[must_use]
    pub fn trainer(statics: &StaticValues) -> Self {
        let read = |uuid, value: &Option<Vec<u8>>, fallback: &[u8]| LocalCharacteristic {
            uuid,
            props: Props::READ,
            static_value: Some(value.clone().unwrap_or_else(|| fallback.to_vec())),
        };
        let dynamic = |uuid, props| LocalCharacteristic {
            uuid,
            props,
            static_value: None,
        };
        Self {
            services: vec![
                LocalService {
                    uuid: uuids::CYCLING_POWER_SERVICE,
                    characteristics: vec![
                        dynamic(uuids::CYCLING_POWER_MEASUREMENT, Props::NOTIFY),
                        read(
                            uuids::CYCLING_POWER_FEATURE,
                            &statics.cycling_power_feature,
                            &FALLBACK_CP_FEATURE,
                        ),
                        read(
                            uuids::SENSOR_LOCATION,
                            &statics.sensor_location,
                            &FALLBACK_SENSOR_LOCATION,
                        ),
                        dynamic(
                            uuids::CYCLING_POWER_CONTROL_POINT,
                            Props::WRITE | Props::INDICATE,
                        ),
                    ],
                },
                LocalService {
                    uuid: uuids::FEC_SERVICE,
                    characteristics: vec![
                        dynamic(uuids::FEC_NOTIFY, Props::NOTIFY),
                        dynamic(
                            uuids::FEC_WRITE,
                            Props::WRITE | Props::WRITE_WITHOUT_RESPONSE,
                        ),
                    ],
                },
            ],
        }
    }

    pub fn characteristics(&self) -> impl Iterator<Item = &LocalCharacteristic> {
        self.services.iter().flat_map(|s| &s.characteristics)
    }
}

#[cfg(test)]
mod tests {
    use thinkrider_ble::{RELAY_NOTIFY, RELAY_WRITABLE};

    use super::*;

    #[test]
    fn exposes_every_relayed_characteristic() {
        let profile = GattProfile::trainer(&StaticValues::default());
        let find = |uuid| profile.characteristics().find(|c| c.uuid == uuid).unwrap();
        for uuid in RELAY_NOTIFY {
            let p = find(uuid).props;
            assert!(p.contains(Props::NOTIFY) || p.contains(Props::INDICATE));
        }
        for uuid in RELAY_WRITABLE {
            assert!(find(uuid).props.is_writable());
        }
    }

    #[test]
    fn does_not_expose_vendor_service() {
        let profile = GattProfile::trainer(&StaticValues::default());
        assert!(
            profile
                .services
                .iter()
                .all(|s| s.uuid != uuids::VENDOR_SERVICE)
        );
    }

    #[test]
    fn uses_trainer_values_then_fallbacks() {
        let statics = StaticValues {
            cycling_power_feature: Some(vec![1, 2, 3, 4]),
            sensor_location: None,
        };
        let profile = GattProfile::trainer(&statics);
        let value = |uuid| {
            profile
                .characteristics()
                .find(|c| c.uuid == uuid)
                .and_then(|c| c.static_value.clone())
        };
        assert_eq!(value(uuids::CYCLING_POWER_FEATURE), Some(vec![1, 2, 3, 4]));
        assert_eq!(value(uuids::SENSOR_LOCATION), Some(vec![0x0D]));
    }
}
