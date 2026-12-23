//! Detects resume from suspend without logind or D-Bus.

use std::io;
use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::ptr;
use std::time::Duration;

/// Smaller differences between the two clocks are measuring noise.
const MIN_SUSPEND: Duration = Duration::from_secs(1);
/// An expiry time that is never reached (year 2242).
const FAR_FUTURE: libc::time_t = 1 << 33;

/// Wakes the event loop on resume and tells a resume apart from a clock change.
pub struct ResumeDetector {
    timer: OwnedFd,
    suspended_total: Duration,
}

impl ResumeDetector {
    /// Arms a timer that never expires, but that the kernel cancels on resume.
    pub fn new() -> io::Result<Self> {
        // SAFETY: plain system call; the result is checked before it becomes an OwnedFd.
        let timer = unsafe {
            let fd = libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        let detector = Self {
            timer,
            suspended_total: suspended_total(),
        };
        detector.arm()?;
        Ok(detector)
    }

    /// Returns true once after each resume.
    pub fn check(&mut self) -> io::Result<bool> {
        let mut expirations = 0u64;
        // SAFETY: a timerfd read writes exactly eight bytes, the size of the variable.
        let length = unsafe { libc::read(self.timer.as_raw_fd(), (&raw mut expirations).cast(), size_of::<u64>()) };
        // ECANCELED: the wall clock jumped, by a resume or an adjustment. The timer must be armed again.
        if length < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ECANCELED) {
            self.arm()?;
        }
        let previous = mem::replace(&mut self.suspended_total, suspended_total());
        Ok(self.suspended_total.saturating_sub(previous) > MIN_SUSPEND)
    }

    /// Arms the timer so that it is cancelled when the wall clock jumps.
    fn arm(&self) -> io::Result<()> {
        // SAFETY: itimerspec is valid when zeroed and lives through the call.
        let result = unsafe {
            let mut expiry: libc::itimerspec = mem::zeroed();
            expiry.it_value.tv_sec = FAR_FUTURE;
            libc::timerfd_settime(
                self.timer.as_raw_fd(),
                libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET,
                &expiry,
                ptr::null_mut(),
            )
        };
        if result < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }
}

impl AsRawFd for ResumeDetector {
    /// Lets poll wait for a resume.
    fn as_raw_fd(&self) -> RawFd {
        self.timer.as_raw_fd()
    }
}

/// Returns the time spent suspended since boot: only BOOTTIME keeps counting during suspend.
fn suspended_total() -> Duration {
    // MONOTONIC is read first, so the difference cannot become negative.
    let monotonic = read_clock(libc::CLOCK_MONOTONIC);
    read_clock(libc::CLOCK_BOOTTIME).saturating_sub(monotonic)
}

/// Reads a kernel clock.
fn read_clock(clock: libc::clockid_t) -> Duration {
    // SAFETY: timespec is valid when zeroed; both clocks always exist on Linux.
    let time = unsafe {
        let mut time: libc::timespec = mem::zeroed();
        libc::clock_gettime(clock, &mut time);
        time
    };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_a_resume_once() {
        let mut detector = ResumeDetector::new().unwrap();
        assert!(!detector.check().unwrap());
        // A suspend since the last check looks like a smaller remembered total.
        detector.suspended_total = detector.suspended_total.saturating_sub(Duration::from_secs(5));
        let had_room = suspended_total() >= Duration::from_secs(5);
        assert_eq!(detector.check().unwrap(), had_room);
        assert!(!detector.check().unwrap());
    }
}
