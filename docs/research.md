# Research and hardware compatibility

Measured on 2026-12-23 on CachyOS (kernel 7.3.9, KDE Plasma on Wayland, amdgpu) with ddcutil 3.0.2. "Measured" means observed on this machine; everything else has a source.

## Verdict

| Part | Suitable | Basis |
| --- | --- | --- |
| Odyssey G75F over DisplayPort | Yes | Measured: switched to HDMI 1 and back, with readback both times |
| CM662 as a host signal | Yes | Measured: the whole USB tree leaves and returns on every switch in the log |
| Control from this PC only | Yes | Measured: DDC/CI kept working while HDMI 1 was showing |

## Monitor: Samsung Odyssey G75F

- **Identity (measured):** manufacturer `SAM`, model `Odyssey G75F`, product code 31087 (0x796f), made in week 49 of 2025. DDC reports controller firmware 0.1. That is not the Samsung firmware version, which is only visible in the monitor's own menu.
- **Input values (measured):** VCP 0x60 lists `11 12 0F`. `0x0f` is DisplayPort and `0x11` is HDMI 1; both were set and confirmed. `0x12` is presumably HDMI 2 and was not tested.
- **While HDMI 1 is showing (measured):** 14 of 14 reads over DisplayPort succeeded, the connector stayed `connected`, and the first command to switch back worked. See [probe-2026-12-23.log](probe-2026-12-23.log).
- **Success codes mean little (measured):** `ddcutil setvcp` returned 0 for a value the monitor ignored. ddcutil also skips its own verification for 0x60 [1]. The service therefore reads the input back itself.
- **Capabilities string:** it lacks a closing parenthesis, so ddcutil reports a parse error. This does not affect 0x60.
- **Vendor commands:** not needed here. The Odyssey G95NC uses vendor codes for split-screen control [2].

Do not copy values from other Samsung models. An Odyssey G7 owner found 0x06, 0x03 and 0x09 [3]; ddcutil's Samsung page lists a model that needs 0x06 for DisplayPort but reports 0x0f [4]. Samsung firmware could change this too, so rerun `tools/probe-input.sh` after a monitor update.

Never try values the monitor does not list: ddcutil's FAQ mentions monitors left power cycling after an untested value [5].

## USB switch: UGREEN CM662

- UGREEN describes 2 host inputs, 4 device ports, and switching by button or wired remote [6]. No software control is documented, and no control interface is visible over USB. The PC can see a switch happen but cannot cause one.
- **What appears here (measured):** a Genesys Logic hub `05e3:0610` (USB 2) with its USB 3 half `05e3:0626`, directly on the PC's port. The mouse receiver hangs off it; the keyboard sits behind further hubs. That this Genesys hub is the CM662 itself is inferred from its position and from the fact that it leaves on every switch.
- **Leaving (measured):** every device disappears, spread over at most about 0.6 s.
- **Returning (measured):** hub first, mouse receiver after about 0.8 s, keyboard after 2.4 to 2.6 s.
- **Identity (measured):** vendor and product IDs, serial numbers and port paths stay the same. Device numbers change each time, so they are unusable as identifiers.

| Role | ID | Port |
| --- | --- | --- |
| Hub in the switch | `05e3:0610` | `3-1` |
| Mouse receiver (Logitech Lightspeed) | `046d:c539` | `3-1.4` |
| Keyboard (Logitech G512) | `046d:c33c` | `3-1.3.1.3` |

`05e3:0610` is a very common hub chip. If another one is ever connected directly to this PC, pin the entry to port `3-1` in the configuration.

## Linux integration

- **Events:** the kernel announces USB changes on a netlink socket, which any user may read, so there is no polling and no need for udev, libudev or pyudev. Each event only triggers a fresh look in `/sys/bus/usb/devices`, which makes order and duplicates irrelevant.
- **Permissions:** ddcutil's default udev rule uses `uaccess`, which only covers the logged-in local user and does not suffice for a systemd service [7]. On this PC the i2c-tools rule also gives group `i2c` read/write access, so the service needs that group and not root.
- **KDE:** nothing in the solution depends on KDE or Wayland. PowerDevil uses the same bus for brightness, and older versions could hold its lock [8]. No conflict appeared in the measurements; the service retries if one does.

## Existing projects

| Project | Why it was not used as is |
| --- | --- |
| [display-switch](https://github.com/haimgel/display-switch) | Follows one USB device; documents a user service, no debounce setting; its docs advise installing it on both computers |
| [lg-input-switcher](https://github.com/Guhan-SenSam/lg-input-switcher) | Closest match (pyudev, settle time, transition-based), but built for LG, watches one hub, and runs only while logged in |
| [usb-soft-kvm](https://github.com/mevdschee/usb-soft-kvm) | udev rules on one keyboard event, which is the single-event trigger the brief rules out |

Decision: use ddcutil for the monitor and the kernel's own interfaces for USB, and write only the decision logic between them.

## Sources

1. [ddcutil: setvcp](https://www.ddcutil.com/command_setvcp/)
2. [g95nc-ddc protocol notes](https://github.com/mwd102/g95nc-ddc/blob/main/docs/protocol.md)
3. [ddcutil issue 388, Odyssey G7](https://github.com/rockowitz/ddcutil/issues/388)
4. [ddcutil wiki: Samsung](https://github.com/rockowitz/ddcutil/wiki/Samsung)
5. [ddcutil FAQ](https://www.ddcutil.com/faq/)
6. [CM662 product description](https://nasertech.com/products/ugreen-usb-3-0-switch-2-computers-sharing-usb-c-a-devices-15705) (reseller; no manufacturer datasheet with chip details was found)
7. [ddcutil: I2C permissions](https://www.ddcutil.com/i2c_permissions/)
8. [KDE bug 481793](https://bugs.kde.org/show_bug.cgi?id=481793)
