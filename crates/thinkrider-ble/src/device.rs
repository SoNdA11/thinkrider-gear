use btleplug::api::{BDAddr, PeripheralProperties};

/// Which advertising peripheral counts as "the trainer".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceFilter {
    /// Advertised name starts with this text (case-sensitive).
    NamePrefix(String),
    /// Exact Bluetooth address.
    Address(BDAddr),
}

impl DeviceFilter {
    /// Matches X2-series trainers (`Think X211-…`) but not the VS200 shifter (`Think VS01-…`).
    pub const DEFAULT_NAME_PREFIX: &'static str = "Think X";

    #[must_use]
    pub fn matches(&self, props: &PeripheralProperties) -> bool {
        match self {
            Self::NamePrefix(prefix) => {
                display_name(props).is_some_and(|name| name.starts_with(prefix.as_str()))
            }
            Self::Address(addr) => props.address == *addr,
        }
    }
}

impl Default for DeviceFilter {
    fn default() -> Self {
        Self::NamePrefix(Self::DEFAULT_NAME_PREFIX.to_owned())
    }
}

/// Best human-readable name from an advertisement.
pub(crate) fn display_name(props: &PeripheralProperties) -> Option<&str> {
    props
        .local_name
        .as_deref()
        .or(props.advertisement_name.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(name: Option<&str>, addr: &str) -> PeripheralProperties {
        PeripheralProperties {
            local_name: name.map(str::to_owned),
            address: addr.parse().unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn default_matches_trainer_not_shifter() {
        let f = DeviceFilter::default();
        assert!(f.matches(&props(Some("Think X211-0030464"), "00:00:00:00:00:01")));
        assert!(!f.matches(&props(Some("Think VS01-0014076"), "00:00:00:00:00:02")));
        assert!(!f.matches(&props(None, "00:00:00:00:00:03")));
    }

    #[test]
    fn address_filter() {
        let f = DeviceFilter::Address("AA:BB:CC:DD:EE:FF".parse().unwrap());
        assert!(f.matches(&props(None, "aa:bb:cc:dd:ee:ff")));
        assert!(!f.matches(&props(Some("Think X211"), "00:00:00:00:00:01")));
    }
}
