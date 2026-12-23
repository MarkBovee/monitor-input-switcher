#!/usr/bin/env bash
# Removes monitor-input-switcher. The configuration stays unless --purge is given.
set -euo pipefail

((EUID == 0)) || { echo "Error: run this script with sudo" >&2; exit 1; }

systemctl disable --now monitor-input-switcher.service || true
rm -f /etc/systemd/system/monitor-input-switcher.service /usr/local/bin/monitor-input-switcher
rm -rf /var/cache/private/monitor-input-switcher /var/cache/monitor-input-switcher
if [[ "${1:-}" == "--purge" ]]; then rm -f /etc/monitor-input-switcher.conf; fi
systemctl daemon-reload
echo "Removed."
