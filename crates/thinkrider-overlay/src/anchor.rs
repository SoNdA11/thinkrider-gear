use std::fmt;
use std::str::FromStr;

use eframe::egui::{Pos2, Vec2, pos2};

/// Screen corner (or edge centre) the overlay sticks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    /// Top-left window position for a window of `window` size on a `monitor`
    /// of the given size, `margin` points away from the edges.
    #[must_use]
    pub fn position(self, monitor: Vec2, window: Vec2, margin: f32) -> Pos2 {
        let left = margin;
        let center = (monitor.x - window.x) / 2.0;
        let right = monitor.x - window.x - margin;
        let top = margin;
        let bottom = monitor.y - window.y - margin;
        let (x, y) = match self {
            Self::TopLeft => (left, top),
            Self::TopCenter => (center, top),
            Self::TopRight => (right, top),
            Self::BottomLeft => (left, bottom),
            Self::BottomCenter => (center, bottom),
            Self::BottomRight => (right, bottom),
        };
        pos2(x.max(0.0), y.max(0.0))
    }

    fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopCenter => "top-center",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomCenter => "bottom-center",
            Self::BottomRight => "bottom-right",
        }
    }
}

impl fmt::Display for Anchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseAnchorError(String);

impl fmt::Display for ParseAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = Anchor::ALL.iter().map(|a| a.name()).collect();
        write!(
            f,
            "unknown anchor {:?}, expected one of: {}",
            self.0,
            names.join(", ")
        )
    }
}

impl std::error::Error for ParseAnchorError {}

impl FromStr for Anchor {
    type Err = ParseAnchorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|a| a.name().eq_ignore_ascii_case(s))
            .ok_or_else(|| ParseAnchorError(s.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    const MONITOR: Vec2 = vec2(1920.0, 1080.0);
    const WINDOW: Vec2 = vec2(200.0, 100.0);

    #[test]
    fn corners() {
        assert_eq!(
            Anchor::TopLeft.position(MONITOR, WINDOW, 20.0),
            pos2(20.0, 20.0)
        );
        assert_eq!(
            Anchor::TopRight.position(MONITOR, WINDOW, 20.0),
            pos2(1700.0, 20.0)
        );
        assert_eq!(
            Anchor::BottomCenter.position(MONITOR, WINDOW, 20.0),
            pos2(860.0, 960.0)
        );
        assert_eq!(
            Anchor::BottomRight.position(MONITOR, WINDOW, 20.0),
            pos2(1700.0, 960.0)
        );
    }

    #[test]
    fn never_off_screen() {
        let tiny = vec2(100.0, 50.0);
        assert_eq!(
            Anchor::BottomRight.position(tiny, WINDOW, 20.0),
            pos2(0.0, 0.0)
        );
    }

    #[test]
    fn round_trips_through_strings() {
        for a in Anchor::ALL {
            assert_eq!(a.to_string().parse::<Anchor>(), Ok(a));
        }
        assert_eq!("TOP-LEFT".parse::<Anchor>(), Ok(Anchor::TopLeft));
        assert!("middle".parse::<Anchor>().is_err());
    }
}
