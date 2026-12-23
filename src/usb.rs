//! USB detection: kernel events say that something changed, sysfs says what is connected.

use std::fs;
use std::io;
use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;

use crate::presence::ConnectedDevice;

const DEVICES_DIR: &str = "/sys/bus/usb/devices";
/// Multicast group in which the kernel announces device changes.
const KERNEL_EVENTS: u32 = 1;

/// Receives USB change notifications from the kernel.
pub struct UsbEvents {
    socket: OwnedFd,
}

impl UsbEvents {
    /// Subscribes to device events. Works without root.
    pub fn subscribe() -> io::Result<Self> {
        // SAFETY: plain socket call; the result is checked before it becomes an OwnedFd.
        let socket = unsafe {
            let fd = libc::socket(
                libc::AF_NETLINK,
                libc::SOCK_DGRAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
                libc::NETLINK_KOBJECT_UEVENT,
            );
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        // SAFETY: sockaddr_nl is valid when zeroed, and bind gets its exact size.
        let result = unsafe {
            let mut address: libc::sockaddr_nl = mem::zeroed();
            address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
            address.nl_groups = KERNEL_EVENTS;
            libc::bind(
                socket.as_raw_fd(),
                (&raw const address).cast(),
                size_of::<libc::sockaddr_nl>() as libc::socklen_t,
            )
        };
        if result < 0 { Err(io::Error::last_os_error()) } else { Ok(Self { socket }) }
    }

    /// Empties the queue and returns whether USB devices may have changed.
    pub fn drain(&self) -> io::Result<bool> {
        let mut changed = false;
        let mut buffer = [0u8; 8192];
        loop {
            // SAFETY: the pointer and length describe a buffer that lives through the call.
            let length = unsafe { libc::recv(self.socket.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len(), 0) };
            if let Ok(length) = usize::try_from(length) {
                changed |= buffer[..length].split(|&byte| byte == 0).any(|field| field == b"SUBSYSTEM=usb");
                continue;
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error() {
                Some(libc::EAGAIN) => return Ok(changed),
                Some(libc::EINTR) => {}
                // Events were lost, so assume that something changed.
                Some(libc::ENOBUFS) => changed = true,
                _ => return Err(error),
            }
        }
    }
}

impl AsRawFd for UsbEvents {
    /// Lets poll wait for USB events.
    fn as_raw_fd(&self) -> RawFd {
        self.socket.as_raw_fd()
    }
}

/// Lists the USB devices that exist right now.
pub fn connected_devices() -> io::Result<Vec<ConnectedDevice>> {
    let entries = fs::read_dir(DEVICES_DIR)?;
    Ok(entries.flatten().filter_map(|entry| describe(&entry.path())).collect())
}

/// Reads one device; returns None for interfaces and for devices that vanish meanwhile.
fn describe(path: &Path) -> Option<ConnectedDevice> {
    let attribute = |name: &str| fs::read_to_string(path.join(name)).ok();
    let id = format!("{}:{}", attribute("idVendor")?.trim(), attribute("idProduct")?.trim());
    Some(ConnectedDevice {
        id,
        port: path.file_name()?.to_str()?.to_string(),
    })
}
