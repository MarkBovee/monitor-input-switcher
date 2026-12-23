//! Switches a monitor input when a USB switch moves between computers.

mod config;
mod job;
mod log;
mod monitor;
mod presence;
mod resume;
mod service;
mod usb;

use std::path::PathBuf;
use std::process::ExitCode;

use config::Config;
use monitor::{InputControl, Monitor};
use presence::{classify, missing_devices};
use service::Service;

const DEFAULT_CONFIG: &str = "/etc/monitor-input-switcher.conf";
const USAGE: &str = "usage: monitor-input-switcher run|check [--config FILE] [--dry-run]
  run        follow the USB switch
  check      show devices and monitor input without changing anything
  --dry-run  with run: log input changes without making them";
/// Tells systemd not to restart: a wrong configuration or command does not fix itself.
const EXIT_BAD_SETUP: u8 = 2;

/// Parsed command line.
struct Options {
    command: String,
    config: PathBuf,
    dry_run: bool,
}

/// Runs the requested command and maps errors to exit codes.
fn main() -> ExitCode {
    let Some(options) = parse_arguments(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(EXIT_BAD_SETUP);
    };
    let config = match Config::load(&options.config) {
        Ok(config) => config,
        Err(reason) => {
            log::error(format_args!("Configuration error: {reason}"));
            return ExitCode::from(EXIT_BAD_SETUP);
        }
    };
    let monitor = Monitor::new(&config);
    let result = match options.command.as_str() {
        "check" => check(&config, &monitor),
        _ => Service::new(config, monitor, options.dry_run)
            .and_then(Service::run)
            .map_err(|error| error.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            log::error(format_args!("{reason}"));
            ExitCode::FAILURE
        }
    }
}

/// Parses the arguments; returns None when they are not understood.
fn parse_arguments(mut arguments: impl Iterator<Item = String>) -> Option<Options> {
    let command = arguments.next().filter(|command| command == "run" || command == "check")?;
    let mut options = Options {
        command,
        config: DEFAULT_CONFIG.into(),
        dry_run: false,
    };
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--config" => options.config = arguments.next()?.into(),
            "--dry-run" => options.dry_run = true,
            _ => return None,
        }
    }
    Some(options)
}

/// Prints the state of the devices and the monitor without changing anything.
fn check(config: &Config, monitor: &impl InputControl) -> Result<(), String> {
    let connected = usb::connected_devices().map_err(|error| error.to_string())?;
    let missing = missing_devices(&config.devices, &connected);
    for device in &config.devices {
        let state = if missing.contains(&device) { "missing" } else { "present" };
        println!("{state}  {}  {}", device.id, device.name);
    }
    println!("USB switch: {}", classify(config, missing.len()).describe());
    println!("Monitor input: 0x{:02x}", monitor.read_input()?);
    Ok(())
}
