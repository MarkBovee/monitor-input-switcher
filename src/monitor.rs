//! Monitor control through the `ddcutil` command.

use std::process::Command;

use crate::config::Config;

/// VCP feature code of the input source.
const INPUT_SOURCE: &str = "60";
/// Seconds before a hanging ddcutil is stopped.
const TIME_LIMIT: &str = "5";

/// Reads and changes a monitor's active input; the error text is meant for the log.
pub trait InputControl {
    fn read_input(&self) -> Result<u8, String>;
    fn write_input(&self, input: u8) -> Result<(), String>;
}

/// A monitor reached through ddcutil.
pub struct Monitor {
    selector: Vec<String>,
}

impl Monitor {
    /// Selects by model, because I2C bus numbers can change between boots.
    pub fn new(config: &Config) -> Self {
        let mut selector = vec!["--model".to_string(), config.model.clone()];
        if let Some(serial) = &config.serial {
            selector.extend(["--sn".to_string(), serial.clone()]);
        }
        Self { selector }
    }

    /// Runs ddcutil with a time limit and returns its output.
    fn ddcutil(&self, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new("timeout")
            .args(["--kill-after=1", TIME_LIMIT, "ddcutil"])
            .args(&self.selector)
            .args(arguments)
            .output()
            .map_err(|error| format!("cannot run ddcutil: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if output.status.success() {
            return Ok(stdout.into_owned());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "ddcutil failed ({}): {}",
            output.status,
            format!("{} {}", stderr.trim(), stdout.trim()).trim()
        ))
    }
}

impl InputControl for Monitor {
    /// Returns the active input as the monitor reports it.
    fn read_input(&self) -> Result<u8, String> {
        let reply = self.ddcutil(&["--brief", "getvcp", INPUT_SOURCE])?;
        parse_reply(&reply).ok_or_else(|| format!("unexpected ddcutil reply: {}", reply.trim()))
    }

    /// Requests an input. Success only means sent: ddcutil also reports it for ignored values.
    fn write_input(&self, input: u8) -> Result<(), String> {
        self.ddcutil(&["setvcp", INPUT_SOURCE, &format!("0x{input:02x}")]).map(|_| ())
    }
}

/// Extracts the value from a line such as `VCP 60 SNC x0f`.
fn parse_reply(reply: &str) -> Option<u8> {
    let value = reply.lines().find_map(|line| line.trim().strip_prefix("VCP 60 SNC x"))?;
    u8::from_str_radix(value, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_reply_is_accepted() {
        assert_eq!(parse_reply("VCP 60 SNC x0f \n"), Some(0x0f));
        assert_eq!(parse_reply("VCP 60 ERR\n"), None);
    }
}
