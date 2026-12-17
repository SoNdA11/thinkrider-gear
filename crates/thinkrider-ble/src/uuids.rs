//! GATT UUIDs of the X2 Max. See `docs/protocol.md` for the full table.

use uuid::Uuid;

/// Vendor (`OneCoder`) service that carries the gear protocol.
pub const VENDOR_SERVICE: Uuid = Uuid::from_u128(0x0000_fd00_0000_1000_8000_0080_5f9b_34fb);
/// Notify: command replies and gear pushes.
pub const VENDOR_NOTIFY: Uuid = Uuid::from_u128(0x0000_fd09_0000_1000_8000_0080_5f9b_34fb);
/// Write without response: commands.
pub const VENDOR_COMMAND: Uuid = Uuid::from_u128(0x0000_fd0a_0000_1000_8000_0080_5f9b_34fb);

/// Cycling Power service and measurement (used by the bridge, phase 3).
pub const CYCLING_POWER_SERVICE: Uuid = Uuid::from_u128(0x0000_1818_0000_1000_8000_0080_5f9b_34fb);
pub const CYCLING_POWER_MEASUREMENT: Uuid =
    Uuid::from_u128(0x0000_2a63_0000_1000_8000_0080_5f9b_34fb);
pub const CYCLING_POWER_FEATURE: Uuid = Uuid::from_u128(0x0000_2a65_0000_1000_8000_0080_5f9b_34fb);
pub const SENSOR_LOCATION: Uuid = Uuid::from_u128(0x0000_2a5d_0000_1000_8000_0080_5f9b_34fb);
pub const CYCLING_POWER_CONTROL_POINT: Uuid =
    Uuid::from_u128(0x0000_2a66_0000_1000_8000_0080_5f9b_34fb);

/// ANT+ FE-C over BLE (used by the bridge, phase 3).
pub const FEC_SERVICE: Uuid = Uuid::from_u128(0x6e40_fec1_b5a3_f393_e0a9_e50e_24dc_ca9e);
pub const FEC_NOTIFY: Uuid = Uuid::from_u128(0x6e40_fec2_b5a3_f393_e0a9_e50e_24dc_ca9e);
pub const FEC_WRITE: Uuid = Uuid::from_u128(0x6e40_fec3_b5a3_f393_e0a9_e50e_24dc_ca9e);
