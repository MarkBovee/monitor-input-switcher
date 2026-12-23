# Design

One small, always-on program on the Linux computer moves the monitor's input along with a USB switch. The other computer needs no software. The measurements behind these choices are in [research.md](research.md).

## Decisions

- **State, not events.** A kernel USB event only triggers a fresh listing of the configured devices. None connected means `Away`, at least `here_devices` means `Here`, and fewer means `Partial`, which changes nothing.
- **Debounce.** A side must hold for its delay before it counts. Any different observation restarts the timer.
- **Act on moves only.** The first settled side is a baseline and sends nothing. A restart or an input chosen by hand is therefore left alone until the switch moves.
- **Grace after start and resume.** USB devices can be missing for a moment, so `Away` has to hold for `grace_delay_ms`. Resume shows as growth of CLOCK_BOOTTIME relative to CLOCK_MONOTONIC. A timerfd with `TFD_TIMER_CANCEL_ON_SET` wakes the program at that moment, so no logind or D-Bus is needed.
- **Verified, bounded changes.** Read the input, stop if it is right, otherwise set it and read it back. ddcutil reports success even for values a monitor ignores, so only the readback counts. After `attempts` failures the program waits for the next move. A new move replaces the running job.
- **No polling.** The program sleeps in `poll` until an event arrives or a deadline passes.
- **ddcutil as a command.** It handles the many monitor quirks in DDC/CI. A time limit of 5 seconds keeps a hanging call from blocking the service.
- **Few dependencies.** USB events come from the kernel's netlink socket and the device list from sysfs, so `libc` is the only crate.

## Service

The unit runs under `DynamicUser` with the `i2c` group, not as root. Two sandbox options must stay off: `PrivateDevices` hides `/dev/i2c-*`, and `PrivateNetwork` hides USB events. Exit code 2 means a configuration error and is not restarted.
