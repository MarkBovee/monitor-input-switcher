# monitor-input-switcher

Makes a monitor follow a USB switch. When the keyboard and mouse move to the other computer, the monitor changes to that computer's input; when they come back, so does the picture.

Built for a Samsung Odyssey G75F and a UGREEN CM662 on CachyOS. Only the Linux desktop runs this program; the laptop needs nothing.

| USB switch on | Monitor input |
| --- | --- |
| CachyOS desktop | DisplayPort (`0x0f`) |
| Laptop | HDMI 1 (`0x11`) |

## Install

Needs Rust to build, plus `ddcutil` and `i2c-tools` to run. PowerDevil already pulls in the last two on KDE; mark them as wanted if you might remove it: `sudo pacman -D --asexplicit ddcutil i2c-tools`.

```bash
cargo build --release
```

```bash
sudo ./install.sh
```

The service starts right away and at every boot, before anyone logs in. Run the same two commands to update; your configuration is kept.

Remove it with `sudo ./uninstall.sh`. Add `--purge` to delete the configuration too.

## Configure

Edit `/etc/monitor-input-switcher.conf`, then run `sudo systemctl restart monitor-input-switcher`. [config.example](config.example) explains every setting.

For other hardware, find the device IDs with `lsusb` and the monitor name with `ddcutil detect`. To find input values, select each input with the monitor's own buttons and run `ddcutil getvcp 60`. Do not guess values: some monitors cope badly with unknown ones.

After replacing the keyboard or mouse, update its `device` line. Two of the three devices must be present for the picture to return to the desktop.

## How it works

1. The kernel announces a USB change. The program then looks up which configured devices are connected; the event itself decides nothing.
2. Two of the three devices present (`here_devices`) means the switch is here. None present means it is on the other computer. A single device changes nothing.
3. That state must hold for a moment (0.1 s here, 0.5 s away; 10 s after start or resume).
4. The program reads the monitor's input, changes it if needed, and reads it back. After five failed attempts it stops until the next switch.

It acts only when the switch moves. An input you pick by hand stays until then, and starting the service never changes the picture. Between events it sleeps.

| File | Task |
| --- | --- |
| `src/usb.rs` | Which USB devices are connected |
| `src/presence.rs` | Which computer has the switch |
| `src/job.rs` | One input change with checks and retries |
| `src/monitor.rs` | Talks to the monitor through `ddcutil` |
| `src/resume.rs` | Notices resume from suspend |
| `src/service.rs` | Connects the parts |

Background: [research and compatibility](docs/research.md), [test plan and results](docs/testing.md), [design decisions](docs/plan.md).

## Troubleshooting

```bash
journalctl -u monitor-input-switcher -n 50
```

```bash
monitor-input-switcher check
```

| Symptom | Cause and fix |
| --- | --- |
| `partly connected (missing: ...)` | The named device is off, replaced or moved. Reconnect it or change its `device` line. |
| `Display not found` | The monitor is off, or `model` does not match `ddcutil detect`. |
| `Permission denied` on `/dev/i2c-*` | `ls -l /dev/i2c-*` must show group `i2c`; the i2c-tools package arranges that. |
| `ETIMEDOUT` or `does not support verification` | Messages from `ddcutil` itself, seen during normal switches. Harmless when `Monitor is on input ...` follows. |
| `Giving up on input ...` | The monitor did not respond. Choose the input by hand; the next switch tries again. |
| The monitor jumps back by itself | The other computer sends no picture, for example because it sleeps. Wake it, or turn off automatic source selection in the monitor's menu. |
| `Configuration error` | The log names the line. The service stays stopped until you fix it and restart it. |

Turn it off for now with `sudo systemctl stop monitor-input-switcher`, or for good with `sudo systemctl disable --now monitor-input-switcher`.

After a monitor firmware update, `tools/probe-input.sh` tests whether the input can still be changed in both directions. It shows the other input for about 12 seconds.
