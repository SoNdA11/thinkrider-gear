//! Always-on-top, transparent, click-through window that shows the gear.
//!
//! The overlay only renders a [`TrainerStatus`]; it does not touch Bluetooth.
//! BLE runs on a Tokio runtime and the window repaints whenever the status
//! changes, so there is no polling and idle CPU stays near zero.

mod anchor;
mod app;
mod config;
mod view;

pub use anchor::{Anchor, ParseAnchorError};
pub use config::OverlayConfig;

use thinkrider_ble::TrainerStatus;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// Opens the overlay and blocks the calling thread until it closes.
///
/// Must be called from the main thread (required by Windows and macOS).
/// The window closes on its own when `shutdown` is cancelled.
pub fn run(
    config: OverlayConfig,
    status: watch::Receiver<TrainerStatus>,
    runtime: &Handle,
    shutdown: CancellationToken,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: config.viewport(),
        ..Default::default()
    };
    let runtime = runtime.clone();
    eframe::run_native(
        "thinkrider-gear",
        options,
        Box::new(move |cc| {
            runtime.spawn(app::wake_on_change(
                cc.egui_ctx.clone(),
                status.clone(),
                shutdown,
            ));
            Ok(Box::new(app::OverlayApp::new(config, status)))
        }),
    )
}
