//! Connects to the X2 Max and shows the gear in an overlay (or the console).

mod cli;
mod report;

use std::time::Duration;

use anyhow::Context as _;
use clap::Parser as _;
use thinkrider_ble::{GearMonitor, MonitorConfig};
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::cli::Cli;

/// Upper bound for the BLE task to disconnect after the window closes.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    init_tracing(cli.verbose);
    if cli.bridge && !thinkrider_bridge::is_supported() {
        anyhow::bail!("--bridge is only available on Windows");
    }

    // The window must own the main thread, so BLE runs on a separate runtime.
    let runtime = tokio::runtime::Runtime::new().context("could not start the async runtime")?;
    let config = MonitorConfig {
        filter: cli.device_filter(),
        ..MonitorConfig::default()
    };
    let mut monitor = runtime
        .block_on(GearMonitor::new(config))
        .context("could not open the Bluetooth adapter")?;
    let status = monitor.subscribe();

    let cancel = CancellationToken::new();
    runtime.spawn(shutdown_on_ctrl_c(cancel.clone()));
    let reporter = runtime.spawn(report::print_changes(status.clone(), cancel.clone()));
    let bridge_task = cli.bridge.then(|| {
        let link = monitor.enable_relay();
        runtime.spawn(run_bridge(link, cancel.clone()))
    });
    let monitor_task = runtime.spawn(monitor.run(cancel.clone()));

    let ui_result = if cli.console {
        runtime.block_on(cancel.cancelled());
        Ok(())
    } else {
        thinkrider_overlay::run(
            cli.overlay_config(),
            status,
            runtime.handle(),
            cancel.clone(),
        )
        .map_err(|e| anyhow::anyhow!("overlay window failed: {e}"))
    };

    // Always disconnect, so the trainer is free for the next central.
    cancel.cancel();
    runtime.block_on(async {
        if tokio::time::timeout(SHUTDOWN_TIMEOUT, monitor_task)
            .await
            .is_err()
        {
            warn!("BLE task did not stop in time");
        }
        if let Some(task) = bridge_task {
            let _ = task.await;
        }
        let _ = reporter.await;
    });
    ui_result
}

/// A bridge failure is fatal: without it the game has no trainer.
async fn run_bridge(link: thinkrider_ble::RelayLink, cancel: CancellationToken) {
    let backend = thinkrider_bridge::PlatformBackend::default();
    if let Err(e) = thinkrider_bridge::run(backend, link, cancel.clone()).await {
        error!(error = %e, "bridge failed, shutting down");
        cancel.cancel();
    }
}

async fn shutdown_on_ctrl_c(cancel: CancellationToken) {
    tokio::select! {
        () = cancel.cancelled() => {}
        result = tokio::signal::ctrl_c() => {
            if result.is_ok() {
                info!("Ctrl-C received, disconnecting");
            }
            cancel.cancel();
        }
    }
}

/// `RUST_LOG` wins; otherwise `-v` raises the level for our crates only.
fn init_tracing(verbose: u8) {
    use tracing_subscriber::EnvFilter;

    let level = match verbose {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(format!(
            "warn,thinkrider_ble={level},thinkrider_bridge={level},thinkrider_gear={level},thinkrider_overlay={level}"
        ))
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
