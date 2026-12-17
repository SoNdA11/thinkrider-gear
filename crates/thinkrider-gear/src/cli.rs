use clap::Parser;
use thinkrider_ble::{BDAddr, DeviceFilter};

#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Cli {
    /// Connect to the trainer whose advertised name starts with this text.
    #[arg(long, default_value = DeviceFilter::DEFAULT_NAME_PREFIX, conflicts_with = "address")]
    pub name_prefix: String,

    /// Connect to this Bluetooth address instead (e.g. AA:BB:CC:DD:EE:FF).
    #[arg(long)]
    pub address: Option<BDAddr>,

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
}
