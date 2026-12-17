use std::fmt;

/// Current gear as reported by the trainer.
///
/// Signed: shifting down from gear 1 gives 0, then -1, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gear(pub i8);

impl Gear {
    #[must_use]
    pub fn get(self) -> i8 {
        self.0
    }
}

impl fmt::Display for Gear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Payload of a `0x17` (gear ratio) reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GearReading {
    pub gear: Gear,
    /// Resistance step between gears, in percent (5, 8 or 12 seen so far).
    pub shift_interval_pct: u8,
}

impl fmt::Display for GearReading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "gear {} (interval {}%)",
            self.gear, self.shift_interval_pct
        )
    }
}
