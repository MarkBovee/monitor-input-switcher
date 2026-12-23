---
status: active
---
# Plan: monitor input follows the USB switch

## Destination
Pressing the UGREEN CM662 button moves the Samsung Odyssey G75F between DisplayPort (this CachyOS PC) and HDMI 1 (laptop). Only this PC runs software. Risk: significant (system service, hardware control).

## Verified facts (this machine, 2026-12-23)
- Monitor `SAM / Odyssey G75F`, controlled with `ddcutil` 3.0.2. VCP 0x60: `0x0f` = DisplayPort, `0x11` = HDMI 1. Both were set and read back.
- The monitor accepts and reports 0x60 over DisplayPort while HDMI 1 is showing; the DP connector stays `connected` (`docs/probe-2026-12-23.log`).
- `ddcutil setvcp` exits 0 even for a value the monitor ignores. `getvcp` exits 1 when the display is not found. Terse read format: `VCP 60 SNC x0f`.
- On switching, the whole USB tree leaves: hub `05e3:0610`, mouse receiver `046d:c539`, keyboard `046d:c33c`. Departure spans up to 0.6 s. On return hub, mouse, keyboard appear at about 0, 0.8 and 2.4-2.6 s. IDs and ports are stable, device numbers are not.
- `/dev/i2c-*` is `root:i2c 0660` (i2c-tools udev rule); `i2c-dev` loads at boot; Python 3.14, pyudev 0.24.4 and ddcutil are installed, all as dependencies of other packages.

## Decisions
- **Build small, on existing parts.** display-switch and lg-input-switcher run per user session, and display-switch follows one USB device with no debounce. Neither meets "works without login" plus "several devices". Reuse the ddcutil CLI for DDC.
- **Rust**, chosen by the user: one small binary that is always on. Only crate: `libc`. USB events come straight from the kernel's netlink socket and the device list from sysfs, so pyudev and libudev are not needed. ddcutil stays, as the control path proven on this monitor.
- **State, not events.** A kernel USB event only triggers a fresh listing of the configured devices: none = `AWAY`; at least `here_devices` (2 of 3) = `HERE`; fewer = `PARTIAL`, which never switches and keeps the last settled side.
- **Debounce.** A side must hold for `away_delay` (0.5 s) or `here_delay` (0.1 s) before it counts. Shortened, together with `here_devices`, after the user asked for a faster response. Any different observation restarts the timer.
- **Act on transitions only.** The first settled side is a baseline and sends nothing, so a restart or a manual input choice is never overridden until the switch itself moves.
- **Grace.** At start and after resume, `AWAY` must hold for `grace_delay` (10 s). Resume is detected as growth of CLOCK_BOOTTIME minus CLOCK_MONOTONIC, checked on every wake-up before events are handled.
- **Monitor job.** Read 0x60; if already right, stop. Otherwise set, wait `verify_delay` (0.7 s), read back. Up to `attempts` (5) with `retry_delay` (2 s), then log an error and stop until the next transition. A new transition replaces the job. Waiting happens in the event loop's poll timeout, never in a sleep.
- **Service.** System unit with `DynamicUser=yes`, `SupplementaryGroups=i2c`, sandboxed, no network namespace (USB events need the host's netlink).

## Contracts
- **Config** (`/etc/monitor-input-switcher.conf`): `key = value` lines; `config.example` lists every key with this PC's values. Unknown keys are errors.
- **Matching.** `port` is the sysfs name (`3-1.4`). Without `port`, an entry matches that ID on any port.
- **Failures.** ddcutil has a 5 s limit. A failed read, failed write or wrong readback each uses one attempt.
- **Resume.** Growth above 1 s counts. A timerfd with TFD_TIMER_CANCEL_ON_SET wakes the loop on resume, so the grace starts then and not at the first later USB event.
- **`--dry-run`** reads the monitor and logs the write it would do.
- **Unit.** `DynamicUser`, `SupplementaryGroups=i2c`, `DevicePolicy=closed` + `DeviceAllow=char-i2c rw`, `RestrictAddressFamilies=AF_UNIX AF_NETLINK`, `CacheDirectory` + `XDG_CACHE_HOME` for ddcutil. No `PrivateDevices`, no `PrivateNetwork`. Exit code 2 (bad config) is not restarted.
- **Install paths.** `/usr/local/bin/monitor-input-switcher`, `/etc/monitor-input-switcher.conf`, `/etc/systemd/system/monitor-input-switcher.service`. `uninstall.sh` keeps the config unless `--purge` is given.

## Files
- `src/`: `config.rs`, `presence.rs` (pure decision logic), `usb.rs` (detection), `monitor.rs` (only ddcutil user), `job.rs` (one bounded input change), `resume.rs`, `service.rs` (event loop), `log.rs`, `main.rs` (`run`, `check`).
- `config.example`, `systemd/monitor-input-switcher.service`, `install.sh`, `uninstall.sh`, `tools/probe-input.sh`, `README.md`, `docs/`.

## Checklist
- [x] Decision logic, job and config: `cargo test`, `cargo clippy`.
- [x] `check` lists real devices and the current input.
- [x] Unit: `systemd-analyze verify` reports only that the binary is not installed yet.
- [x] Live from a terminal: both directions passed. Laptop to desktop was measured before the speed-up; the faster timing is still open.
- [ ] Installed service: user runs `install.sh` (needs their password), unit is `active`, both directions show a confirmed change in `journalctl -u monitor-input-switcher`.
- [x] Docs state which tests were not performed.

## Out of scope
- Software on the laptop; GUI; several monitors; polling for the monitor's return after retries run out.

## Gate ledger
| Gate | Result | By | Diff |
| --- | --- | --- | --- |
| PLAN_CHECK | 4 P1, all fixed in this file | fresh read-only reviewer | docs/plan.md, uncommitted |
| REVIEW | Pass, no P0/P1; two P2 fixed | fresh reviewer | tree before the speed-up |
| AUDIT | Pass, no P0/P1 | fresh auditor | tree before the speed-up |
| AUDIT (delta) | Pass, no P0/P1 | same auditor | speed-up: `here_devices`, shorter delays |
