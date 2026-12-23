# Test plan and results

Results from 2026-12-23. "Simulated" means a unit test with a fake clock, device list or monitor.

| # | Test | Steps | Expected | Result |
| --- | --- | --- | --- | --- |
| 1 | Start with the switch here | Restart the service | `Starting position: this computer`, picture unchanged | Simulated |
| 2 | Start with the switch away | Same, switch on laptop | `Starting position: other computer` after 10 s, picture unchanged | Passed live |
| 3 | Desktop to laptop | Press the switch | HDMI 1 appears | Passed live, 1.9 s |
| 4 | Laptop to desktop | Press the switch | DisplayPort appears | Passed live, 4.1 s (before the speed-up) |
| 5 | Repeated switching | Press 10 times, a few seconds apart | Picture ends on the right computer | Not performed |
| 6 | Only the keyboard gone | Unplug it | No change | Simulated |
| 7 | Only the mouse gone | Unplug the receiver | No change | Simulated |
| 8 | Monitor off | Turn it off, press the switch | At most 5 attempts, then `Giving up` | Simulated |
| 9 | DDC/CI briefly unavailable | - | Retry succeeds | Simulated |
| 10 | Suspend and resume | Suspend, wake, wait 15 s | No change unless the switch moved | Simulated |
| 11 | Input chosen by hand | Change it with the monitor's buttons | Stays until the switch moves | Follows from the design; not tested live |
| 12 | Installed service | `sudo ./install.sh`, then tests 3 and 4 | Same, seen in `journalctl` | Not performed |

Run the simulated tests with `cargo test`.

## Latency, laptop to desktop

Measured live on 2026-12-23, counted from the kernel's first USB event.

| Moment | Time |
| --- | --- |
| Hub appears | 0.0 s |
| Mouse receiver appears | 0.8 s |
| Keyboard appears | 2.4 s |
| Decision, after the 0.5 s wait | 3.0 s |
| Monitor confirms DisplayPort | 4.1 s |

Most of this was the keyboard registering. Since then the program decides once two of the three devices are back and waits 0.1 s instead of 0.5 s. That should bring the total to about 2 s; not measured yet. The input command itself goes out about a second before the confirmation. How long the monitor then takes to show a picture was not measured.

## Latency, desktop to laptop

Measured live on 2026-12-23 with the faster settings, counted from the kernel's first USB event.

| Moment | Time |
| --- | --- |
| Last device gone | 0.4 s |
| Decision, after the 0.5 s wait | 0.9 s |
| Input command starts | 1.0 s |
| Monitor confirms HDMI 1 | 1.9 s |

## Resource use

Release build: 391 kB binary, 2.6 MB of memory, no measurable CPU time in 20 idle seconds.

## Known limitations

- If the monitor is off or unreachable for all attempts, it is not corrected when it returns. Press the switch again or choose the input by hand.
- A press shorter than the waiting time is ignored on purpose.
- A sleeping laptop may send no picture; what the monitor does then depends on its own settings.
- If the service was not running while the switch moved, it does not catch up. The same goes for a press back within 10 seconds of a start on the other computer.
