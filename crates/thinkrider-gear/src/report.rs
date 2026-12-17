//! Prints status changes to stdout: one line per gear change.
//!
//! Link state goes to the log (stderr) so stdout stays easy to pipe.

use thinkrider_ble::{LinkState, TrainerStatus};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tracing::info;

pub async fn print_changes(mut rx: watch::Receiver<TrainerStatus>, cancel: CancellationToken) {
    let mut last = rx.borrow_and_update().clone();
    loop {
        tokio::select! {
            () = cancel.cancelled() => break,
            changed = rx.changed() => if changed.is_err() { break },
        }
        let now = rx.borrow_and_update().clone();
        if now.link != last.link {
            log_link(&now.link);
        }
        if now.gear != last.gear
            && let Some(reading) = now.gear
        {
            println!("Gear {} ({}%)", reading.gear, reading.shift_interval_pct);
        }
        last = now;
    }
}

fn log_link(link: &LinkState) {
    match link {
        LinkState::Scanning => info!("scanning for trainer"),
        LinkState::Connecting { name } => info!("connecting to {name}"),
        LinkState::Connected { name } => info!("connected to {name}"),
        LinkState::Disconnected { retry_in } => info!("retrying in {}s", retry_in.as_secs()),
    }
}
