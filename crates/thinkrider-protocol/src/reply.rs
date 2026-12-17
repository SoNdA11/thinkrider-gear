use thiserror::Error;

use crate::{Frame, FrameError, Gear, GearReading, REPLY_HEADER, command};

/// Why a notification could not be decoded as a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ReplyError {
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error("not a reply frame (header {0:#04x})")]
    NotAReply(u8),
    #[error("command {command:#04x}: payload of {len} bytes is malformed")]
    BadPayload { command: u8, len: usize },
}

/// A decoded notification from `0xFD09`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Reply to [`Request::GetGear`](crate::Request::GetGear), also pushed on every shift.
    Gear(GearReading),
    /// A valid reply for a command this crate does not decode yet.
    Other { command: u8, payload: Vec<u8> },
}

impl Reply {
    pub fn parse(bytes: &[u8]) -> Result<Self, ReplyError> {
        let frame = Frame::parse(bytes)?;
        if frame.header() != REPLY_HEADER {
            return Err(ReplyError::NotAReply(frame.header()));
        }
        match frame.command() {
            command::GET_GEAR_RATIO => match *frame.payload() {
                [interval, gear] => Ok(Self::Gear(GearReading {
                    gear: Gear(i8::from_ne_bytes([gear])),
                    shift_interval_pct: interval,
                })),
                _ => Err(ReplyError::BadPayload {
                    command: frame.command(),
                    len: frame.payload().len(),
                }),
            },
            other => Ok(Self::Other {
                command: other,
                payload: frame.payload().to_vec(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gear(bytes: &[u8]) -> GearReading {
        match Reply::parse(bytes).unwrap() {
            Reply::Gear(g) => g,
            other @ Reply::Other { .. } => panic!("expected gear reply, got {other:?}"),
        }
    }

    #[test]
    fn decodes_query_reply() {
        let g = gear(&[0xD9, 0x06, 0x17, 0x05, 0x01, 0xFC]);
        assert_eq!(g.gear, Gear(1));
        assert_eq!(g.shift_interval_pct, 5);
    }

    #[test]
    fn decodes_pushed_shift() {
        let g = gear(&[0xD9, 0x06, 0x17, 0x08, 0x05, 0x03]);
        assert_eq!(g.gear, Gear(5));
        assert_eq!(g.shift_interval_pct, 8);
    }

    #[test]
    fn gear_is_signed() {
        let body = [0xD9, 0x06, 0x17, 0x08, 0xFF];
        let mut frame = body.to_vec();
        frame.push(crate::checksum(&body));
        assert_eq!(gear(&frame).gear, Gear(-1));
    }

    #[test]
    fn rejects_request_header() {
        assert_eq!(
            Reply::parse(&[0xA5, 0x04, 0x17, 0xC0]),
            Err(ReplyError::NotAReply(0xA5))
        );
    }

    #[test]
    fn keeps_unknown_commands() {
        let body = [0xD9, 0x05, 0x18, 0x01];
        let mut frame = body.to_vec();
        frame.push(crate::checksum(&body));
        assert_eq!(
            Reply::parse(&frame),
            Ok(Reply::Other {
                command: 0x18,
                payload: vec![0x01]
            })
        );
    }
}
