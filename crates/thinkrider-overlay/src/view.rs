//! Pure mapping from [`TrainerStatus`] to what is drawn, kept apart from egui
//! so it can be unit-tested.

use thinkrider_ble::{LinkState, TrainerStatus};

/// How much the gear can be trusted right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Freshness {
    /// Connected and the gear is current.
    Live,
    /// Link is down; showing the last known gear.
    Stale,
    /// No gear seen yet.
    Waiting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GearView {
    /// Big number, e.g. "5", "-1", or "–" when unknown.
    pub gear: String,
    /// Small line under the number.
    pub caption: String,
    pub freshness: Freshness,
}

impl From<&TrainerStatus> for GearView {
    fn from(status: &TrainerStatus) -> Self {
        let connected = matches!(status.link, LinkState::Connected { .. });
        let (gear, freshness) = match status.gear {
            Some(r) if connected => (r.gear.to_string(), Freshness::Live),
            Some(r) => (r.gear.to_string(), Freshness::Stale),
            None => ("–".to_owned(), Freshness::Waiting),
        };
        let caption = match (&status.link, status.gear) {
            (LinkState::Connected { .. }, Some(r)) => format!("GEAR · {}%", r.shift_interval_pct),
            (LinkState::Connected { .. }, None) => "READING…".to_owned(),
            (LinkState::Scanning, _) => "SEARCHING…".to_owned(),
            (LinkState::Connecting { .. }, _) => "CONNECTING…".to_owned(),
            (LinkState::Disconnected { .. }, _) => "NO TRAINER".to_owned(),
        };
        Self {
            gear,
            caption,
            freshness,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use thinkrider_ble::protocol::{Gear, GearReading};

    use super::*;

    fn status(link: LinkState, gear: Option<i8>) -> TrainerStatus {
        TrainerStatus {
            link,
            gear: gear.map(|g| GearReading {
                gear: Gear(g),
                shift_interval_pct: 8,
            }),
        }
    }

    fn connected() -> LinkState {
        LinkState::Connected {
            name: "Think X211".into(),
        }
    }

    #[test]
    fn live_gear() {
        let v = GearView::from(&status(connected(), Some(5)));
        assert_eq!(v.gear, "5");
        assert_eq!(v.caption, "GEAR · 8%");
        assert_eq!(v.freshness, Freshness::Live);
    }

    #[test]
    fn negative_gear() {
        assert_eq!(GearView::from(&status(connected(), Some(-1))).gear, "-1");
    }

    #[test]
    fn stale_after_disconnect() {
        let link = LinkState::Disconnected {
            retry_in: Duration::from_secs(2),
        };
        let v = GearView::from(&status(link, Some(3)));
        assert_eq!(v.gear, "3");
        assert_eq!(v.caption, "NO TRAINER");
        assert_eq!(v.freshness, Freshness::Stale);
    }

    #[test]
    fn waiting_before_first_reading() {
        let v = GearView::from(&status(LinkState::Scanning, None));
        assert_eq!(v.gear, "–");
        assert_eq!(v.caption, "SEARCHING…");
        assert_eq!(v.freshness, Freshness::Waiting);
    }
}
