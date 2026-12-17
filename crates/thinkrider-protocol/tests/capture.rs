//! Replays `docs/captures/shift-up-down.log` through the decoder.

use thinkrider_protocol::{Gear, Reply};

const CAPTURE: &str = include_str!("../../../docs/captures/shift-up-down.log");

fn fd09_frames() -> impl Iterator<Item = Vec<u8>> {
    CAPTURE.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        // Skip non-data lines such as "subscribed fd09".
        fields.next()?.parse::<f64>().ok()?;
        if fields.next()? != "fd09" {
            return None;
        }
        Some(
            fields
                .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
                .collect(),
        )
    })
}

#[test]
fn capture_decodes_to_expected_gear_sequence() {
    let gears: Vec<i8> = fd09_frames()
        .map(|f| match Reply::parse(&f).expect("valid frame") {
            Reply::Gear(r) => {
                assert_eq!(r.shift_interval_pct, 8);
                r.gear.get()
            }
            other @ Reply::Other { .. } => panic!("unexpected reply {other:?}"),
        })
        .collect();

    // Shifted 1→5→1→8→3 during the capture.
    let expected: Vec<i8> = (1..=5)
        .chain((1..5).rev())
        .chain(2..=8)
        .chain((3..8).rev())
        .collect();
    assert_eq!(gears, expected);
    assert_eq!(gears.last().copied().map(Gear), Some(Gear(3)));
}
