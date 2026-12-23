//! Log lines on stderr, with a priority prefix that journald understands.

use std::fmt::Arguments;
use std::io::{IsTerminal, stderr};

/// Logs normal progress.
pub fn info(message: Arguments) {
    write(6, message);
}

/// Logs a problem that will be retried.
pub fn warn(message: Arguments) {
    write(4, message);
}

/// Logs a problem that needs attention.
pub fn error(message: Arguments) {
    write(3, message);
}

/// Writes one line; the prefix is left out when a person reads the terminal.
fn write(priority: u8, message: Arguments) {
    // journald reads a priority per line, so a message must not span several.
    let message = message.to_string().replace('\n', " | ");
    if stderr().is_terminal() {
        eprintln!("{message}");
    } else {
        eprintln!("<{priority}>{message}");
    }
}
