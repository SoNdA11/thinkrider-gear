//! BLE bridge: a virtual trainer that games connect to instead of the X2 Max.
//!
//! ```text
//! X2 Max ──BLE──▶ thinkrider-ble ──RelayLink──▶ bridge ──BLE (CPS + FE-C)──▶ game
//! ```
//!
//! The relay logic in [`run`] is platform-neutral and talks to the radio
//! through the [`Backend`] / [`VirtualPeripheral`] traits. The real backend is
//! `WinRT` (`GattServiceProvider`); other platforms get a stub that reports
//! the bridge as unsupported.

mod error;
mod peripheral;
mod profile;
mod relay;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod winrt;

pub use error::{Error, Result};
pub use peripheral::{Backend, Started, VirtualPeripheral};
pub use profile::{GattProfile, LocalCharacteristic, LocalService, Props};
pub use relay::run;

/// Backend for the platform this binary was built for.
#[cfg(windows)]
pub type PlatformBackend = winrt::WinRtBackend;
/// Backend for the platform this binary was built for.
#[cfg(not(windows))]
pub type PlatformBackend = unsupported::UnsupportedBackend;

/// Whether this build has a working backend.
#[must_use]
pub const fn is_supported() -> bool {
    cfg!(windows)
}
