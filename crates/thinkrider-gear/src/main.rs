//! Phase 1 CLI: connect to the X2 Max and print the gear on every change.

mod cli;
mod report;

use anyhow::Context as _;
use clap::Parser as _;
use thinkrider_ble::{GearMonitor, MonitorConfig};
use tokio_util::sync::CancellationToken;
use tracing::info;

use crate::cli::Cli;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    init_tracing(cli.verbose);

    let config = MonitorConfig {
        filter: cli.device_filter(),
        ..MonitorConfig::default()
    };
    let monitor = GearMonitor::new(config)
        .await
        .context("could not open the Bluetooth adapter")?;

    let cancel = CancellationToken::new();
    let reporter = tokio::spawn(report::print_changes(monitor.subscribe(), cancel.clone()));
    tokio::spawn(shutdown_on_ctrl_c(cancel.clone()));

    monitor.run(cancel.clone()).await;
    cancel.cancel();
    reporter.await.context("reporter task panicked")?;
    Ok(())
}

async fn shutdown_on_ctrl_c(cancel: CancellationToken) {
    if tokio::signal::ctrl_c().await.is_ok() {
        info!("Ctrl-C received, disconnecting");
    }
    cancel.cancel();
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
            "warn,thinkrider_ble={level},thinkrider_gear={level}"
        ))
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
