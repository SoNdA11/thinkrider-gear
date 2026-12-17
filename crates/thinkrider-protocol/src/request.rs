use crate::{REQUEST_HEADER, checksum, command};

/// Requests that may be written to `0xFD0A`.
///
/// Only read-only queries live here. Anything that changes trainer behaviour
/// must be added consciously, after asking the rider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Request {
    /// Ask for the current gear and shift interval. The reply arrives on `0xFD09`.
    GetGear,
}

impl Request {
    #[must_use]
    pub fn encode(self) -> Vec<u8> {
        let cmd = match self {
            Self::GetGear => command::GET_GEAR_RATIO,
        };
        let mut frame = vec![REQUEST_HEADER, 4, cmd];
        frame.push(checksum(&frame));
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_get_gear() {
        assert_eq!(Request::GetGear.encode(), [0xA5, 0x04, 0x17, 0xC0]);
    }
}
