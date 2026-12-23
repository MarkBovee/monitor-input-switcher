# monitor-input-switcher

[![CI](https://github.com/MarkBovee/monitor-input-switcher/actions/workflows/ci.yml/badge.svg)](https://github.com/MarkBovee/monitor-input-switcher/actions/workflows/ci.yml)

Makes a monitor follow a USB switch. When the keyboard and mouse move to the other computer, the monitor changes to that computer's input; when they come back, so does the picture. A plain USB switch then works like a KVM.

It runs as a small systemd service on one Linux computer. The other computer needs nothing and can run any operating system.

## Will it work for me?

You need:

- Linux with systemd, and a monitor connected to both computers.
- A USB switch that disconnects its devices from the inactive computer.
- A monitor that accepts input changes over DDC/CI, also while it shows the other input. This varies per model, so test it first.

Tested on one setup: Samsung Odyssey G75F, UGREEN CM662, CachyOS, AMD graphics. Changes took about 2 seconds. One monitor is supported.

## Install

Building needs Rust 1.88 or newer. Running needs `ddcutil` and `i2c-tools`, for example on Arch or CachyOS:

```bash
sudo pacman -S ddcutil i2c-tools
```

Restart the computer, or run `sudo modprobe i2c-dev`, if `ddcutil detect` finds no monitor after that.

Then clone this repository and run inside it:

```bash
cargo build --release
```

```bash
sudo ./install.sh
```

The first installation does not start the service, because the settings have to match your hardware first. After that it starts at every boot, before anyone logs in. To update, pull and run the same two commands; your configuration is kept and a running service restarts.

## Configure

Edit `/etc/monitor-input-switcher.conf`. [config.example](config.example) explains every setting.

1. **Monitor:** `ddcutil detect` shows the model name.
2. **Inputs:** `ddcutil getvcp 60` shows the value of this computer's input. For the other one, run `sleep 15; ddcutil getvcp 60`, select the other input with the monitor's own buttons while it waits, and switch back to read the result. Do not guess values: some monitors cope badly with unknown ones.
3. **Devices:** run `lsusb` with the switch on this computer and again with it on the other. Use the devices that disappear, including the switch's own hub.

Test whether the monitor can be switched back. This shows the other input for about 12 seconds, so keep the monitor's buttons within reach. Fill in your own model and values:

```bash
MODEL="Odyssey G75F" tools/probe-input.sh 0x11 0x0f
```

Check the settings, then start the service:

```bash
monitor-input-switcher check
```

```bash
sudo systemctl start monitor-input-switcher
```

After a later change, run `sudo systemctl restart monitor-input-switcher`.

## How it works

1. The kernel announces a USB change. The program then looks up which configured devices are connected; the event itself decides nothing.
2. At least `here_devices` devices present means the switch is here. None present means it is on the other computer. Anything in between changes nothing.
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

Background: [research and compatibility](docs/research.md), [test plan and results](docs/testing.md), [design decisions](docs/design.md).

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

## Remove

```bash
sudo ./uninstall.sh
```

Add `--purge` to delete the configuration too.

## Contributing

Issues and pull requests are welcome, including reports about other monitors and switches. Before a pull request, run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

Report security problems privately through the repository's Security tab.

## License

[MIT](LICENSE)
