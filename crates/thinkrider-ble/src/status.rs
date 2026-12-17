use std::time::Duration;

use thinkrider_protocol::GearReading;

/// Connection state of the trainer link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkState {
    /// Looking for an advertising trainer.
    Scanning,
    /// Trainer found; connecting and discovering services.
    Connecting { name: String },
    /// Subscribed to gear notifications.
    Connected { name: String },
    /// Link lost or attempt failed; waiting before the next try.
    Disconnected { retry_in: Duration },
}

/// Everything a consumer needs to render the trainer state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrainerStatus {
    pub link: LinkState,
    /// Last known gear. Kept across disconnects so a UI can show it as stale.
    pub gear: Option<GearReading>,
}

impl Default for TrainerStatus {
    fn default() -> Self {
        Self {
            link: LinkState::Scanning,
            gear: None,
        }
    }
}

impl TrainerStatus {
    /// True when `gear` reflects the trainer right now.
    #[must_use]
    pub fn is_live(&self) -> bool {
        matches!(self.link, LinkState::Connected { .. }) && self.gear.is_some()
    }
}
