//! Reads the `key = value` configuration file.

use std::fs;
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

/// A shared USB device; without a port it matches on any port.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpectedDevice {
    pub id: String,
    pub port: Option<String>,
    pub name: String,
}

/// Waiting times and the retry limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    pub away_delay: Duration,
    pub here_delay: Duration,
    pub grace_delay: Duration,
    pub verify_delay: Duration,
    pub retry_delay: Duration,
    pub attempts: u32,
}

impl Default for Timing {
    /// Values based on the measurements in docs/research.md.
    fn default() -> Self {
        Self {
            away_delay: Duration::from_millis(500),
            here_delay: Duration::from_millis(100),
            grace_delay: Duration::from_millis(10_000),
            verify_delay: Duration::from_millis(700),
            retry_delay: Duration::from_millis(2000),
            attempts: 5,
        }
    }
}

/// Complete, validated configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub model: String,
    pub serial: Option<String>,
    pub here_input: u8,
    pub away_input: u8,
    pub devices: Vec<ExpectedDevice>,
    /// How many devices must be connected before the switch counts as being here.
    pub here_devices: usize,
    pub timing: Timing,
}

impl Config {
    /// Loads the file, or explains what is wrong with it.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Self::parse(&text)
    }

    /// Parses the file contents. Unknown keys are errors, so typing mistakes do not go unnoticed.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut model, mut serial, mut here_input, mut away_input) = (None, None, None, None);
        let mut devices = Vec::new();
        let mut here_devices = None;
        let mut seen = Vec::new();
        let mut timing = Timing::default();

        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let in_line = |reason: String| format!("line {}: {reason}", index + 1);
            let (key, value) = line.split_once('=').ok_or_else(|| in_line("expected key = value".into()))?;
            let (key, value) = (key.trim(), value.trim());
            if value.is_empty() {
                return Err(in_line(format!("{key} has no value")));
            }
            // Only devices may repeat; a second value elsewhere would silently win.
            if key != "device" && seen.contains(&key) {
                return Err(in_line(format!("{key} is set twice")));
            }
            seen.push(key);
            match key {
                "model" => model = Some(value.to_string()),
                "serial" => serial = Some(value.to_string()),
                "here_input" => here_input = Some(parse_input(value).map_err(in_line)?),
                "away_input" => away_input = Some(parse_input(value).map_err(in_line)?),
                "device" => devices.push(parse_device(value).map_err(in_line)?),
                "here_devices" => here_devices = Some(usize::from(parse_positive(value, u8::MAX).map_err(in_line)?)),
                "away_delay_ms" => timing.away_delay = parse_delay(value).map_err(in_line)?,
                "here_delay_ms" => timing.here_delay = parse_delay(value).map_err(in_line)?,
                "grace_delay_ms" => timing.grace_delay = parse_delay(value).map_err(in_line)?,
                "verify_delay_ms" => timing.verify_delay = parse_delay(value).map_err(in_line)?,
                "retry_delay_ms" => timing.retry_delay = parse_delay(value).map_err(in_line)?,
                "attempts" => timing.attempts = parse_positive(value, 100).map_err(in_line)?,
                _ => return Err(in_line(format!("unknown key {key}"))),
            }
        }

        let config = Self {
            model: model.ok_or("model is missing")?,
            serial,
            here_input: here_input.ok_or("here_input is missing")?,
            away_input: away_input.ok_or("away_input is missing")?,
            here_devices: here_devices.unwrap_or(devices.len()),
            devices,
            timing,
        };
        if config.here_input == config.away_input {
            return Err("here_input and away_input must differ".into());
        }
        if config.devices.is_empty() {
            return Err("at least one device is required".into());
        }
        if config.here_devices > config.devices.len() {
            return Err("here_devices is higher than the number of devices".into());
        }
        Ok(config)
    }
}

/// Parses a hexadecimal input value such as 0x0f.
fn parse_input(value: &str) -> Result<u8, String> {
    // Hex only: ddcutil prints inputs in hex, and a bare "11" would be ambiguous.
    value
        .strip_prefix("0x")
        .and_then(|digits| u8::from_str_radix(digits, 16).ok())
        .filter(|&input| input > 0)
        .ok_or_else(|| format!("input must look like 0x0f, got {value}"))
}

/// Parses `vendor:product[@port] name`.
fn parse_device(value: &str) -> Result<ExpectedDevice, String> {
    let (selector, name) = value.split_once(char::is_whitespace).unwrap_or((value, value));
    let (id, port) = match selector.split_once('@') {
        Some((id, port)) => (id, Some(port.to_string())),
        None => (selector, None),
    };
    let is_hex4 = |part: &str| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    // A space before the @ would otherwise turn the port into a name and silently match any port.
    if port.as_deref() == Some("") || name.trim_start().starts_with('@') {
        return Err(format!("port must follow the id directly, as in 05e3:0610@3-1, got {value}"));
    }
    if !id.split_once(':').is_some_and(|(vendor, product)| is_hex4(vendor) && is_hex4(product)) {
        return Err(format!("device must look like 046d:c33c, got {id}"));
    }
    Ok(ExpectedDevice {
        id: id.to_ascii_lowercase(),
        port,
        name: name.trim().to_string(),
    })
}

/// Parses a delay in milliseconds, at most one hour.
fn parse_delay(value: &str) -> Result<Duration, String> {
    parse_positive(value, 3_600_000).map(Duration::from_millis)
}

/// Parses a whole number from 1 up to the given limit.
fn parse_positive<T: FromStr + PartialOrd + From<u8> + std::fmt::Display>(value: &str, limit: T) -> Result<T, String> {
    value
        .parse()
        .ok()
        .filter(|number| *number >= T::from(1) && *number <= limit)
        .ok_or_else(|| format!("expected a whole number from 1 to {limit}, got {value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "model = M\nhere_input = 0x0f\naway_input = 0x11\ndevice = 05E3:0610@3-1 USB hub\n";

    #[test]
    fn shipped_example_is_valid() {
        let config = Config::parse(include_str!("../config.example")).unwrap();
        assert_eq!(
            (config.here_input, config.away_input, config.devices.len(), config.here_devices),
            (0x0f, 0x11, 3, 2)
        );
        assert_eq!(config.timing, Timing::default());
    }

    #[test]
    fn device_has_id_port_and_name() {
        let device = &Config::parse(VALID).unwrap().devices[0];
        assert_eq!(
            (device.id.as_str(), device.port.as_deref(), device.name.as_str()),
            ("05e3:0610", Some("3-1"), "USB hub")
        );
    }

    #[test]
    fn mistakes_are_rejected() {
        for extra in [
            "typo = 1",
            "attempts = 0",
            "model = Other",
            "here_devices = 2",
            "away_delay_ms = -5",
            "away_input = 11",
            "away_input = 0x0f",
            "device = keyboard",
            "device = 05e3:0610@ hub",
            "device = 05e3:0610 @3-1",
            "serial =",
        ] {
            assert!(Config::parse(&format!("{VALID}{extra}\n")).is_err(), "accepted: {extra}");
        }
        for required in VALID.lines() {
            assert!(Config::parse(&VALID.replace(required, "")).is_err(), "accepted without: {required}");
        }
    }
}
