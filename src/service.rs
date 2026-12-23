//! Event loop that connects USB detection to monitor control.

use std::io;
use std::os::fd::AsRawFd;
use std::time::Instant;

use crate::config::Config;
use crate::job::InputJob;
use crate::log;
use crate::monitor::InputControl;
use crate::presence::{Settled, Side, SideTracker, classify, missing_devices};
use crate::resume::ResumeDetector;
use crate::usb::{UsbEvents, connected_devices};

/// Follows the USB switch until the process is stopped.
pub struct Service<M> {
    config: Config,
    monitor: M,
    dry_run: bool,
    events: UsbEvents,
    resume: ResumeDetector,
    tracker: SideTracker,
    job: Option<InputJob>,
}

impl<M: InputControl> Service<M> {
    /// Connects the parts. Nothing is sent to the monitor yet.
    pub fn new(config: Config, monitor: M, dry_run: bool) -> io::Result<Self> {
        // Subscribing precedes the first listing, so no change can fall in between.
        let events = UsbEvents::subscribe()?;
        let tracker = SideTracker::new(config.timing.clone(), Instant::now());
        Ok(Self {
            config,
            monitor,
            dry_run,
            events,
            resume: ResumeDetector::new()?,
            tracker,
            job: None,
        })
    }

    /// Handles changes forever and sleeps when nothing is due. Only returns on a system error.
    pub fn run(mut self) -> io::Result<()> {
        let mode = if self.dry_run { " (dry run)" } else { "" };
        log::info(format_args!("Watching {} USB devices{mode}", self.config.devices.len()));
        self.observe()?;
        loop {
            self.settle();
            self.advance_job();
            self.wait()?;
            // Resume goes first: devices missing after a resume must get the grace period.
            let resumed = self.resume.check()?;
            if resumed {
                log::info(format_args!("Resumed from suspend, giving USB devices time to return"));
                self.tracker.restart_grace(Instant::now());
            }
            if self.events.drain()? || resumed {
                self.observe()?;
            }
        }
    }

    /// Lists the devices and passes the result to the tracker.
    fn observe(&mut self) -> io::Result<()> {
        let connected = connected_devices()?;
        let missing = missing_devices(&self.config.devices, &connected);
        let side = classify(&self.config, missing.len());
        if self.tracker.observe(side, Instant::now()) {
            let names: Vec<&str> = missing.iter().map(|device| device.name.as_str()).collect();
            let names = if names.is_empty() { "none".to_string() } else { names.join(", ") };
            log::info(format_args!("Shared devices: {} (missing: {names})", side.describe()));
        }
        Ok(())
    }

    /// Starts an input change when the switch has really moved.
    fn settle(&mut self) {
        let now = Instant::now();
        match self.tracker.settle(now) {
            None => {}
            Some(Settled::Baseline(side)) => log::info(format_args!("Starting position: {}; monitor left as it is", side.describe())),
            Some(Settled::Moved(side)) => {
                log::info(format_args!("USB switch moved to {}", side.describe()));
                let target = if side == Side::Here { self.config.here_input } else { self.config.away_input };
                // Replacing the job also drops retries for the previous direction.
                self.job = Some(InputJob::new(target, self.config.timing.clone(), self.dry_run, now));
            }
        }
    }

    /// Runs the current job's next step when it is due.
    fn advance_job(&mut self) {
        if let Some(job) = &mut self.job
            && job.next_step().is_some_and(|due| due <= Instant::now())
        {
            job.step(&self.monitor, Instant::now);
        }
    }

    /// Sleeps until an event arrives or the next deadline passes.
    fn wait(&self) -> io::Result<()> {
        let deadline = [self.tracker.deadline(), self.job.as_ref().and_then(InputJob::next_step)]
            .into_iter()
            .flatten()
            .min();
        // Rounding up prevents waking just before the deadline and spinning; -1 waits without limit.
        let timeout_ms = deadline.map_or(-1, |due| {
            due.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000) as libc::c_int
        });
        let mut sources = [self.events.as_raw_fd(), self.resume.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // SAFETY: the array and its length match, and it lives through the call.
        let result = unsafe { libc::poll(sources.as_mut_ptr(), sources.len() as libc::nfds_t, timeout_ms) };
        match io::Error::last_os_error() {
            error if result < 0 && error.kind() != io::ErrorKind::Interrupted => Err(error),
            _ => Ok(()),
        }
    }
}
