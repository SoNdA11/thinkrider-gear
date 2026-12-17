use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("the BLE bridge is only available on Windows")]
    Unsupported,
    #[error("this Bluetooth adapter cannot act as a peripheral (needed to talk to the game)")]
    PeripheralRoleUnsupported,
    #[error("{during} failed: {reason}")]
    Platform {
        during: &'static str,
        reason: String,
    },
    #[error("the virtual peripheral stopped unexpectedly")]
    BackendClosed,
    #[cfg(windows)]
    #[error("WinRT error: {0}")]
    WinRt(#[from] windows::core::Error),
}
