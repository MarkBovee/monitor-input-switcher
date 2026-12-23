//! One input change: read, write, verify, with a limited number of attempts.

use std::time::Instant;

use crate::config::Timing;
use crate::log;
use crate::monitor::InputControl;

/// Moves the monitor to one input in short steps, so the event loop stays responsive.
pub struct InputJob {
    target: u8,
    timing: Timing,
    dry_run: bool,
    started: Instant,
    failures: u32,
    awaiting_check: bool,
    next_step: Option<Instant>,
}

impl InputJob {
    /// Prepares the job; the first step is due immediately.
    pub fn new(target: u8, timing: Timing, dry_run: bool, now: Instant) -> Self {
        Self {
            target,
            timing,
            dry_run,
            started: now,
            failures: 0,
            awaiting_check: false,
            next_step: Some(now),
        }
    }

    /// Returns when the next step is due, or None when the job has ended.
    pub fn next_step(&self) -> Option<Instant> {
        self.next_step
    }

    /// Performs the next action. The clock is read afterwards because ddcutil takes time.
    pub fn step(&mut self, monitor: &impl InputControl, clock: impl Fn() -> Instant) {
        if let Err(reason) = self.advance(monitor, &clock) {
            self.record_failure(&reason, clock());
        }
    }

    /// Ends the job if the input is right; otherwise writes it, or reports a failed check.
    fn advance(&mut self, monitor: &impl InputControl, clock: &impl Fn() -> Instant) -> Result<(), String> {
        let current = monitor.read_input()?;
        if current == self.target {
            let elapsed = clock().duration_since(self.started).as_secs_f32();
            log::info(format_args!("Monitor is on input 0x{current:02x} ({elapsed:.1} s after the decision)"));
            self.next_step = None;
        } else if self.awaiting_check {
            return Err(format!("monitor still reports input 0x{current:02x}"));
        } else if self.dry_run {
            log::info(format_args!("Dry run: would change input 0x{current:02x} to 0x{:02x}", self.target));
            self.next_step = None;
        } else {
            log::info(format_args!("Changing input 0x{current:02x} to 0x{:02x}", self.target));
            monitor.write_input(self.target)?;
            self.awaiting_check = true;
            self.next_step = Some(clock() + self.timing.verify_delay);
        }
        Ok(())
    }

    /// Schedules another attempt, or gives up at the limit.
    fn record_failure(&mut self, reason: &str, now: Instant) {
        self.failures += 1;
        self.awaiting_check = false;
        if self.failures >= self.timing.attempts {
            log::error(format_args!(
                "Giving up on input 0x{:02x} after {} attempts: {reason}",
                self.target, self.failures
            ));
            self.next_step = None;
        } else {
            log::warn(format_args!("Attempt {} of {} failed: {reason}", self.failures, self.timing.attempts));
            self.next_step = Some(now + self.timing.retry_delay);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const DISPLAYPORT: u8 = 0x0f;
    const HDMI1: u8 = 0x11;

    /// Simulates a monitor that can be unreachable or ignore writes.
    struct FakeMonitor {
        input: Cell<u8>,
        failing_reads: Cell<u32>,
        ignores_writes: bool,
        writes: RefCell<Vec<u8>>,
    }

    impl InputControl for FakeMonitor {
        fn read_input(&self) -> Result<u8, String> {
            match self.failing_reads.get() {
                0 => Ok(self.input.get()),
                left => {
                    self.failing_reads.set(left - 1);
                    Err("Display not found".into())
                }
            }
        }

        fn write_input(&self, input: u8) -> Result<(), String> {
            self.writes.borrow_mut().push(input);
            if !self.ignores_writes {
                self.input.set(input);
            }
            Ok(())
        }
    }

    /// Runs a job towards HDMI 1 on a simulated clock and returns the monitor afterwards.
    fn run_job(start_input: u8, failing_reads: u32, ignores_writes: bool, dry_run: bool) -> FakeMonitor {
        let monitor = FakeMonitor {
            input: Cell::new(start_input),
            failing_reads: Cell::new(failing_reads),
            ignores_writes,
            writes: RefCell::default(),
        };
        let mut now = Instant::now();
        let mut job = InputJob::new(HDMI1, Timing::default(), dry_run, now);
        for _ in 0..50 {
            let Some(due) = job.next_step() else { return monitor };
            now = due;
            job.step(&monitor, || now);
        }
        panic!("job did not end");
    }

    #[test]
    fn changes_the_input_once() {
        assert_eq!(*run_job(DISPLAYPORT, 0, false, false).writes.borrow(), [HDMI1]);
    }

    #[test]
    fn sends_nothing_when_already_right_or_in_a_dry_run() {
        assert!(run_job(HDMI1, 0, false, false).writes.borrow().is_empty());
        assert!(run_job(DISPLAYPORT, 0, false, true).writes.borrow().is_empty());
    }

    #[test]
    fn recovers_from_a_temporary_failure() {
        assert_eq!(run_job(DISPLAYPORT, 2, false, false).input.get(), HDMI1);
    }

    #[test]
    fn gives_up_at_the_limit() {
        assert!(run_job(DISPLAYPORT, 99, false, false).writes.borrow().is_empty());
        assert_eq!(run_job(DISPLAYPORT, 0, true, false).writes.borrow().len(), 5);
    }
}
