//! Frame codec for the `ThinkRider` X2 Max vendor service (`0xFD00`).
//!
//! The protocol is documented in `docs/protocol.md`. This crate is pure (no I/O)
//! so it can be tested on any platform and reused by the overlay and the bridge.
//!
//! Only **read-only** requests can be encoded here. Commands that change trainer
//! behaviour (set gear ratio, reset gear) are deliberately left out so they cannot
//! be sent by accident.

mod frame;
mod gear;
mod reply;
mod request;

pub use frame::{Frame, FrameError, checksum};
pub use gear::{Gear, GearReading};
pub use reply::{Reply, ReplyError};
pub use request::Request;

/// First byte of every frame written by the app to `0xFD0A`.
pub const REQUEST_HEADER: u8 = 0xA5;

/// First byte of every frame notified by the trainer on `0xFD09`.
pub const REPLY_HEADER: u8 = 0xD9;

/// Command identifiers used in byte 2 of a frame.
pub mod command {
    /// Set gear ratio / shift interval. Changes trainer behaviour; never encoded here.
    pub const SET_GEAR_RATIO: u8 = 0x16;
    /// Get current gear and shift interval. Read-only.
    pub const GET_GEAR_RATIO: u8 = 0x17;
}
