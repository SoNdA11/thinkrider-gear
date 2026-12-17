use clap::Parser;
use thinkrider_ble::{BDAddr, DeviceFilter};
use thinkrider_overlay::{Anchor, OverlayConfig};

#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Cli {
    /// Connect to the trainer whose advertised name starts with this text.
    #[arg(long, default_value = DeviceFilter::DEFAULT_NAME_PREFIX, conflicts_with = "address")]
    pub name_prefix: String,

    /// Connect to this Bluetooth address instead (e.g. AA:BB:CC:DD:EE:FF).
    #[arg(long)]
    pub address: Option<BDAddr>,

    /// Act as the game's trainer: advertise Cycling Power + FE-C and relay
    /// traffic to the X2 Max (Windows only).
    #[arg(long)]
    pub bridge: bool,

    /// Print gears to the console only; no overlay window.
    #[arg(long)]
    pub console: bool,

    /// Screen position of the overlay.
    #[arg(long, default_value_t = Anchor::default())]
    pub anchor: Anchor,

    /// Distance from the screen edges, in points.
    #[arg(long, default_value_t = 24.0)]
    pub margin: f32,

    /// Overlay size multiplier.
    #[arg(long, default_value_t = 1.0, value_parser = parse_scale)]
    pub scale: f32,

    /// Background opacity, 0.0 (invisible) to 1.0 (solid black).
    #[arg(long, default_value_t = 0.55, value_parser = parse_unit)]
    pub opacity: f32,

    /// Make the overlay react to the mouse: drag to move, Esc or right-click to close.
    #[arg(long)]
    pub interactive: bool,

    /// More logging (-v debug, -vv trace). `RUST_LOG` overrides this.
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

impl Cli {
    pub fn device_filter(&self) -> DeviceFilter {
        match self.address {
            Some(addr) => DeviceFilter::Address(addr),
            None => DeviceFilter::NamePrefix(self.name_prefix.clone()),
        }
    }
}

impl Cli {
    pub fn overlay_config(&self) -> OverlayConfig {
        OverlayConfig {
            anchor: self.anchor,
            margin: self.margin,
            scale: self.scale,
            background_opacity: self.opacity,
            click_through: !self.interactive,
        }
    }
}

fn parse_scale(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("{e}"))?;
    if (0.25..=8.0).contains(&v) {
        Ok(v)
    } else {
        Err("must be between 0.25 and 8".into())
    }
}

fn parse_unit(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("{e}"))?;
    if (0.0..=1.0).contains(&v) {
        Ok(v)
    } else {
        Err("must be between 0 and 1".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_is_consistent() {
        use clap::CommandFactory as _;
        Cli::command().debug_assert();
    }

    #[test]
    fn address_overrides_name() {
        let cli = Cli::parse_from(["thinkrider-gear", "--address", "AA:BB:CC:DD:EE:FF"]);
        assert!(matches!(cli.device_filter(), DeviceFilter::Address(_)));
        let cli = Cli::parse_from(["thinkrider-gear"]);
        assert_eq!(cli.device_filter(), DeviceFilter::default());
    }

    #[test]
    fn overlay_options() {
        let cli = Cli::parse_from([
            "thinkrider-gear",
            "--anchor",
            "bottom-left",
            "--interactive",
        ]);
        let cfg = cli.overlay_config();
        assert_eq!(cfg.anchor, Anchor::BottomLeft);
        assert!(!cfg.click_through);
        assert!(Cli::try_parse_from(["thinkrider-gear", "--opacity", "2"]).is_err());
        assert!(Cli::try_parse_from(["thinkrider-gear", "--anchor", "middle"]).is_err());
    }
}
