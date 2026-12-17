use thiserror::Error;

/// Smallest valid frame: header, length, command, checksum.
const MIN_FRAME_LEN: usize = 4;

/// Sum of all bytes modulo 256, as used by the trailing checksum byte.
#[must_use]
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))
}

/// Why a byte buffer is not a valid frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    #[error("frame too short: {0} bytes")]
    TooShort(usize),
    #[error("declared length {declared} does not fit buffer of {actual} bytes")]
    LengthMismatch { declared: usize, actual: usize },
    #[error("bad checksum: expected {expected:#04x}, got {actual:#04x}")]
    BadChecksum { expected: u8, actual: u8 },
}

/// A checksum-verified frame, borrowed from the notification buffer.
///
/// Layout: `HH LL CC <payload…> SS`, where `LL` is the total frame length and
/// `SS = sum(HH..payload) & 0xFF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    header: u8,
    command: u8,
    payload: &'a [u8],
}

impl<'a> Frame<'a> {
    /// Validates length and checksum. Bytes after the declared length are ignored.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, FrameError> {
        if bytes.len() < MIN_FRAME_LEN {
            return Err(FrameError::TooShort(bytes.len()));
        }
        let declared = usize::from(bytes[1]);
        if declared < MIN_FRAME_LEN || declared > bytes.len() {
            return Err(FrameError::LengthMismatch {
                declared,
                actual: bytes.len(),
            });
        }
        let frame = &bytes[..declared];
        let (body, sum) = frame.split_at(declared - 1);
        let expected = checksum(body);
        if expected != sum[0] {
            return Err(FrameError::BadChecksum {
                expected,
                actual: sum[0],
            });
        }
        Ok(Self {
            header: body[0],
            command: body[2],
            payload: &body[3..],
        })
    }

    #[must_use]
    pub fn header(&self) -> u8 {
        self.header
    }

    #[must_use]
    pub fn command(&self) -> u8 {
        self.command
    }

    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_wraps() {
        assert_eq!(checksum(&[0xA5, 0x04, 0x17]), 0xC0);
        assert_eq!(checksum(&[0xD9, 0x06, 0x17, 0x08, 0x01]), 0xFF);
        assert_eq!(checksum(&[0xD9, 0x06, 0x17, 0x08, 0x02]), 0x00);
    }

    #[test]
    fn parses_valid_frame() {
        let f = Frame::parse(&[0xD9, 0x06, 0x17, 0x05, 0x01, 0xFC]).unwrap();
        assert_eq!(f.header(), 0xD9);
        assert_eq!(f.command(), 0x17);
        assert_eq!(f.payload(), &[0x05, 0x01]);
    }

    #[test]
    fn ignores_trailing_bytes() {
        let f = Frame::parse(&[0xD9, 0x06, 0x17, 0x05, 0x01, 0xFC, 0xAA]).unwrap();
        assert_eq!(f.payload(), &[0x05, 0x01]);
    }

    #[test]
    fn rejects_short_buffer() {
        assert_eq!(Frame::parse(&[0xD9, 0x06]), Err(FrameError::TooShort(2)));
    }

    #[test]
    fn rejects_truncated_frame() {
        assert_eq!(
            Frame::parse(&[0xD9, 0x06, 0x17, 0x05, 0x01]),
            Err(FrameError::LengthMismatch {
                declared: 6,
                actual: 5
            })
        );
    }

    #[test]
    fn rejects_bad_checksum() {
        assert_eq!(
            Frame::parse(&[0xD9, 0x06, 0x17, 0x05, 0x01, 0x00]),
            Err(FrameError::BadChecksum {
                expected: 0xFC,
                actual: 0x00
            })
        );
    }
}
