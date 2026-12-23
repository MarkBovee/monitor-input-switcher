#!/usr/bin/env bash
# Installs or updates monitor-input-switcher as a system service. Keeps an existing configuration.
# A first installation is not started: device IDs and input values differ per setup.
set -euo pipefail

SOURCE_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
BINARY="$SOURCE_DIR/target/release/monitor-input-switcher"
CONFIG_FILE=/etc/monitor-input-switcher.conf
UNIT=monitor-input-switcher.service

# Prints an error and stops.
fail() { echo "Error: $*" >&2; exit 1; }

((EUID == 0)) || fail "run this script with sudo"
[[ -x "$BINARY" ]] || fail "build first, without sudo: cargo build --release"
command -v ddcutil >/dev/null || fail "ddcutil is not installed"
getent group i2c >/dev/null || fail "group i2c does not exist (install i2c-tools)"

install -m 755 "$BINARY" /usr/local/bin/monitor-input-switcher
first_install=false
if [[ ! -e "$CONFIG_FILE" ]]; then
    first_install=true
    install -m 644 "$SOURCE_DIR/config.example" "$CONFIG_FILE"
fi
install -m 644 "$SOURCE_DIR/systemd/$UNIT" "/etc/systemd/system/$UNIT"

systemctl daemon-reload
if "$first_install"; then
    systemctl enable "$UNIT"
    echo "Installed, not started yet. Next:"
    echo "  1. Set your monitor and devices in $CONFIG_FILE"
    echo "  2. Check them:  monitor-input-switcher check"
    echo "  3. Start:       sudo systemctl start monitor-input-switcher"
    exit 0
fi

# An update respects a service that was stopped or not configured yet.
if ! systemctl is-active --quiet "$UNIT"; then
    echo "Updated. The service was not running and stays stopped; start it with: sudo systemctl start monitor-input-switcher"
    exit 0
fi

systemctl restart "$UNIT"
# A configuration error stops the service just after a successful start.
sleep 1
systemctl is-active --quiet "$UNIT" || fail "the service stopped; see: journalctl -u monitor-input-switcher -n 20"
echo "Updated and restarted. Follow the log with: journalctl -fu monitor-input-switcher"
