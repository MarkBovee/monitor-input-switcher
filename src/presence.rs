//! Decides which computer holds the USB switch. Pure logic without I/O.

use std::time::Instant;

use crate::config::{Config, ExpectedDevice, Timing};

/// Where the shared devices are, seen from this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Here,
    Away,
    /// Only some devices are connected, which says nothing about the switch.
    Partial,
}

impl Side {
    /// Describes the side for the log.
    pub fn describe(self) -> &'static str {
        match self {
            Side::Here => "this computer",
            Side::Away => "other computer",
            Side::Partial => "partly connected",
        }
    }
}

/// A USB device that exists right now.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectedDevice {
    pub id: String,
    pub port: String,
}

/// Returns the expected devices that are not connected.
pub fn missing_devices<'a>(expected: &'a [ExpectedDevice], connected: &[ConnectedDevice]) -> Vec<&'a ExpectedDevice> {
    let matches = |device: &ExpectedDevice, other: &ConnectedDevice| device.id == other.id && device.port.as_ref().is_none_or(|port| *port == other.port);
    expected.iter().filter(|device| !connected.iter().any(|other| matches(device, other))).collect()
}

/// None present is Away, at least `here_devices` present is Here, anything in between is Partial.
pub fn classify(config: &Config, missing_count: usize) -> Side {
    match config.devices.len() - missing_count {
        0 => Side::Away,
        // Not waiting for every device saves time: a keyboard can take seconds to register.
        present if present >= config.here_devices => Side::Here,
        _ => Side::Partial,
    }
}

/// What a newly settled side means.
#[derive(Debug, PartialEq, Eq)]
pub enum Settled {
    /// The first known position. Acting on it would override a manual input choice at every start.
    Baseline(Side),
    /// The switch really moved.
    Moved(Side),
}

/// Turns observations into settled sides: a side counts after being observed without interruption
/// for its delay. Partial never settles, so losing one device keeps the current side.
pub struct SideTracker {
    timing: Timing,
    settled: Option<Side>,
    observed: Side,
    observed_since: Instant,
    grace_until: Instant,
}

impl SideTracker {
    /// Starts without a settled side and with the grace period active.
    pub fn new(timing: Timing, now: Instant) -> Self {
        let grace_until = now + timing.grace_delay;
        Self {
            timing,
            settled: None,
            observed: Side::Partial,
            observed_since: now,
            grace_until,
        }
    }

    /// Records an observation and returns whether it differs from the previous one.
    pub fn observe(&mut self, side: Side, now: Instant) -> bool {
        let changed = side != self.observed;
        if changed {
            self.observed = side;
            self.observed_since = now;
        }
        changed
    }

    /// Holds back Away again, because USB devices can vanish briefly after resume.
    pub fn restart_grace(&mut self, now: Instant) {
        self.grace_until = now + self.timing.grace_delay;
    }

    /// Returns when the observed side will count, or None if nothing is pending.
    pub fn deadline(&self) -> Option<Instant> {
        match self.observed {
            side if Some(side) == self.settled => None,
            Side::Partial => None,
            Side::Here => Some(self.observed_since + self.timing.here_delay),
            Side::Away => Some(self.grace_until.max(self.observed_since + self.timing.away_delay)),
        }
    }

    /// Accepts the observed side once it is due.
    pub fn settle(&mut self, now: Instant) -> Option<Settled> {
        if now < self.deadline()? {
            return None;
        }
        let side = self.observed;
        Some(match self.settled.replace(side) {
            None => Settled::Baseline(side),
            Some(_) => Settled::Moved(side),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Returns a tracker settled on `side`, the time 100 s later, and a helper for milliseconds.
    fn settled_on(side: Side) -> (SideTracker, impl Fn(u64) -> Instant) {
        let start = Instant::now();
        let mut tracker = SideTracker::new(Timing::default(), start);
        tracker.observe(side, start);
        let base = start + Duration::from_secs(100);
        assert_eq!(tracker.settle(base), Some(Settled::Baseline(side)));
        (tracker, move |ms| base + Duration::from_millis(ms))
    }

    #[test]
    fn one_device_is_never_enough_and_away_needs_all_gone() {
        let config = Config::parse(include_str!("../config.example")).unwrap();
        let sides = [0, 1, 2, 3].map(|missing| classify(&config, missing));
        assert_eq!(sides, [Side::Here, Side::Here, Side::Partial, Side::Away]);
    }

    #[test]
    fn port_is_checked_only_when_configured() {
        let hub = |port: Option<&str>| ExpectedDevice {
            id: "05e3:0610".into(),
            port: port.map(Into::into),
            name: "hub".into(),
        };
        let connected = [ConnectedDevice {
            id: "05e3:0610".into(),
            port: "3-1".into(),
        }];
        assert!(missing_devices(&[hub(None), hub(Some("3-1"))], &connected).is_empty());
        assert_eq!(missing_devices(&[hub(Some("1-2"))], &connected).len(), 1);
    }

    #[test]
    fn moves_both_ways_after_the_delay() {
        let (mut tracker, at) = settled_on(Side::Here);
        tracker.observe(Side::Partial, at(0));
        tracker.observe(Side::Away, at(300));
        assert_eq!(tracker.settle(at(799)), None);
        assert_eq!(tracker.settle(at(800)), Some(Settled::Moved(Side::Away)));
        tracker.observe(Side::Partial, at(5000));
        assert_eq!(tracker.settle(at(7000)), None);
        tracker.observe(Side::Here, at(7500));
        assert_eq!(tracker.settle(at(7600)), Some(Settled::Moved(Side::Here)));
    }

    #[test]
    fn short_interruption_and_partial_loss_do_nothing() {
        let (mut tracker, at) = settled_on(Side::Here);
        tracker.observe(Side::Away, at(0));
        tracker.observe(Side::Here, at(400));
        assert_eq!(tracker.settle(at(50_000)), None);
        tracker.observe(Side::Partial, at(60_000));
        assert_eq!(tracker.settle(at(900_000)), None);
    }

    #[test]
    fn grace_after_resume_delays_but_does_not_hide_a_move() {
        let (mut tracker, at) = settled_on(Side::Here);
        tracker.restart_grace(at(0));
        tracker.observe(Side::Away, at(0));
        assert_eq!(tracker.settle(at(9_999)), None);
        assert_eq!(tracker.settle(at(10_000)), Some(Settled::Moved(Side::Away)));
    }
}
