//! Phone-presence lock state. Time is passed in, so the rules can be tested without a radio.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Disabled,
    Paused,
    Searching,
    Present,
    Lost,
}

/// What the lock knows about the phone in the current unlocked stretch.
///
/// A phone has to be seen once before losing it can start a countdown. That keeps a phone that is
/// off, out of reach or left behind at startup from locking the computer straight away.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    enabled: bool,
    armed: bool,
    known: bool,
    present: bool,
    last_seen: Option<Instant>,
    lost_since: Option<Instant>,
    paused_until: Option<Instant>,
}

impl Machine {
    pub fn new(enabled: bool) -> Self {
        Self { enabled, ..Default::default() }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn is_paused(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|t| t > now)
    }
    pub fn is_lost(&self) -> bool {
        self.lost_since.is_some()
    }
    pub fn phase(&self, now: Instant) -> Phase {
        if !self.enabled {
            Phase::Disabled
        } else if self.is_paused(now) {
            Phase::Paused
        } else if !self.armed {
            Phase::Searching
        } else if self.present {
            Phase::Present
        } else {
            Phase::Lost
        }
    }
    /// Whether the last answer from the radio was known, and whether it saw the phone.
    pub fn signal(&self) -> Option<bool> {
        self.known.then_some(self.present)
    }
    /// Turn the lock on or off from the menu. Turning it on needs the phone seen now, or on the
    /// next look, before a loss can count. A pause belongs to the old setting and is cleared.
    pub fn set_enabled(&mut self, on: bool, now: Instant, present: Option<bool>) {
        self.enabled = on;
        self.armed = false;
        self.lost_since = None;
        self.paused_until = None;
        if on {
            self.known = present.is_some();
            self.present = present == Some(true);
            if self.present {
                self.armed = true;
                self.last_seen = Some(now);
            }
        }
    }
    /// A fresh answer from the radio: the phone answered, or it did not.
    pub fn observe(&mut self, present: bool, now: Instant) {
        self.known = true;
        self.present = present;
        if present {
            self.last_seen = Some(now);
            if self.enabled {
                self.armed = true;
            }
            self.lost_since = None;
        } else if self.enabled && self.armed && !self.is_paused(now) && self.lost_since.is_none() {
            self.lost_since = Some(now);
        }
    }
    /// No usable answer: no phone chosen, radio off, or Bluetooth failed. Do not lock.
    pub fn unavailable(&mut self) {
        self.known = false;
        self.present = false;
        self.armed = false;
        self.lost_since = None;
    }
    /// The session was locked or unlocked. The phone has to be seen again in the new stretch.
    /// A timed pause belongs to the person, not to the session, and stays.
    pub fn on_unlock(&mut self) {
        self.armed = false;
        self.lost_since = None;
    }
    pub fn on_locked(&mut self) {
        self.armed = false;
        self.lost_since = None;
    }
    /// Suppress locking until `until`. A countdown that was running stops; if the phone is still
    /// gone when the pause ends, it starts again from the end of the pause.
    pub fn pause(&mut self, until: Instant, now: Instant) {
        if until <= now {
            return;
        }
        self.paused_until = Some(until);
        self.lost_since = None;
    }
    /// End a pause early. A phone that is gone starts its countdown again from now.
    pub fn resume(&mut self, now: Instant) {
        self.paused_until = None;
        if self.enabled && self.armed && !self.present && self.lost_since.is_none() {
            self.lost_since = Some(now);
        }
    }
    /// Check whether it is time to lock. Returns `true` once, when the lock should happen.
    pub fn tick(&mut self, now: Instant, absent_secs: u32, idle_secs: u32, idle_now: u32, unlocked: bool) -> bool {
        if self.paused_until.is_some_and(|t| now >= t) {
            self.paused_until = None;
            if self.enabled && self.armed && !self.present && self.lost_since.is_none() {
                self.lost_since = Some(now);
            }
        }
        if !self.enabled || !unlocked || self.is_paused(now) || !self.armed || self.present {
            return false;
        }
        let Some(since) = self.lost_since else { return false };
        if now.saturating_duration_since(since) < Duration::from_secs(absent_secs as u64) {
            return false;
        }
        if idle_secs > 0 && idle_now < idle_secs {
            return false;
        }
        self.armed = false;
        self.lost_since = None;
        true
    }
    /// Time left before the countdown runs out, while it is running.
    pub fn remaining(&self, now: Instant, absent_secs: u32) -> Option<Duration> {
        let since = self.lost_since?;
        Some(Duration::from_secs(absent_secs as u64).saturating_sub(now.saturating_duration_since(since)))
    }
    pub fn paused_remaining(&self, now: Instant) -> Option<Duration> {
        self.paused_until.filter(|t| *t > now).map(|t| t.saturating_duration_since(now))
    }
    pub fn last_seen_age(&self, now: Instant) -> Option<Duration> {
        self.last_seen.map(|t| now.saturating_duration_since(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant {
        let base = Instant::now();
        base + Duration::from_millis(ms)
    }

    #[test]
    fn locks_once_after_a_seen_phone_goes_away() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        assert_eq!(m.phase(t0), Phase::Present);
        m.observe(false, t0 + Duration::from_secs(1));
        assert_eq!(m.phase(t0 + Duration::from_secs(1)), Phase::Lost);
        assert!(!m.tick(t0 + Duration::from_secs(40), 45, 0, 0, true));
        assert!(!m.tick(t0 + Duration::from_secs(45), 45, 0, 0, false));
        assert!(m.tick(t0 + Duration::from_secs(46), 45, 0, 0, true));
        assert!(!m.tick(t0 + Duration::from_secs(47), 45, 0, 0, true));
        assert_eq!(m.phase(t0 + Duration::from_secs(47)), Phase::Searching);
        // It takes another sighting before a second lock can happen.
        m.observe(false, t0 + Duration::from_secs(50));
        assert!(!m.tick(t0 + Duration::from_secs(200), 45, 0, 0, true));
        m.observe(true, t0 + Duration::from_secs(201));
        m.observe(false, t0 + Duration::from_secs(202));
        assert!(m.tick(t0 + Duration::from_secs(247), 45, 0, 0, true));
    }

    #[test]
    fn a_phone_never_seen_does_not_lock() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(false, t0);
        assert_eq!(m.phase(t0), Phase::Searching);
        assert!(!m.tick(t0 + Duration::from_secs(600), 45, 0, 0, true));
    }

    #[test]
    fn reconnect_cancels_the_countdown() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(10));
        let early = t0 + Duration::from_secs(30);
        assert_eq!(m.remaining(early, 45), Some(Duration::from_secs(25)));
        m.observe(true, early);
        assert_eq!(m.phase(early), Phase::Present);
        assert!(!m.tick(t0 + Duration::from_secs(100), 45, 0, 0, true));
    }

    #[test]
    fn idle_time_is_required_when_asked() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0);
        let late = t0 + Duration::from_secs(60);
        assert!(!m.tick(late, 45, 30, 10, true));
        assert!(m.is_lost());
        assert!(m.tick(late + Duration::from_secs(1), 45, 30, 30, true));
    }

    #[test]
    fn unavailable_bluetooth_forgets_the_armed_state() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(5));
        m.unavailable();
        assert_eq!(m.phase(t0 + Duration::from_secs(6)), Phase::Searching);
        assert!(!m.tick(t0 + Duration::from_secs(600), 45, 0, 0, true));
        m.observe(true, t0 + Duration::from_secs(601));
        assert_eq!(m.phase(t0 + Duration::from_secs(601)), Phase::Present);
    }

    #[test]
    fn unlocking_needs_the_phone_seen_again() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(5));
        m.on_locked();
        m.on_unlock();
        assert_eq!(m.phase(t0 + Duration::from_secs(20)), Phase::Searching);
        m.observe(false, t0 + Duration::from_secs(21));
        assert!(!m.tick(t0 + Duration::from_secs(200), 45, 0, 0, true));
        m.observe(true, t0 + Duration::from_secs(201));
        m.observe(false, t0 + Duration::from_secs(202));
        assert!(m.tick(t0 + Duration::from_secs(247), 45, 0, 0, true));
    }

    #[test]
    fn a_pause_stops_the_countdown_and_restarts_it_when_over() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(1));
        let pause_end = t0 + Duration::from_secs(60);
        m.pause(pause_end, t0 + Duration::from_secs(10));
        assert_eq!(m.phase(t0 + Duration::from_secs(20)), Phase::Paused);
        assert_eq!(m.paused_remaining(t0 + Duration::from_secs(20)), Some(Duration::from_secs(40)));
        assert!(!m.tick(pause_end - Duration::from_secs(1), 45, 0, 0, true));
        // At expiry the phone is still gone: a fresh countdown starts now, not at the first loss.
        assert!(!m.tick(pause_end, 45, 0, 0, true));
        assert_eq!(m.phase(pause_end), Phase::Lost);
        assert_eq!(m.remaining(pause_end, 45), Some(Duration::from_secs(45)));
        assert!(!m.tick(pause_end + Duration::from_secs(44), 45, 0, 0, true));
        assert!(m.tick(pause_end + Duration::from_secs(45), 45, 0, 0, true));
    }

    #[test]
    fn a_pause_with_the_phone_back_does_not_lock_afterwards() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(1));
        let pause_end = t0 + Duration::from_secs(60);
        m.pause(pause_end, t0 + Duration::from_secs(10));
        m.observe(true, t0 + Duration::from_secs(20));
        assert!(!m.tick(pause_end, 45, 0, 0, true));
        assert_eq!(m.phase(pause_end), Phase::Present);
        assert!(!m.tick(pause_end + Duration::from_secs(100), 45, 0, 0, true));
    }

    #[test]
    fn resuming_early_starts_the_countdown_again() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(1));
        let pause_end = t0 + Duration::from_secs(3600);
        m.pause(pause_end, t0 + Duration::from_secs(10));
        m.resume(t0 + Duration::from_secs(20));
        assert_eq!(m.phase(t0 + Duration::from_secs(20)), Phase::Lost);
        assert_eq!(m.remaining(t0 + Duration::from_secs(20), 45), Some(Duration::from_secs(45)));
        assert!(!m.tick(t0 + Duration::from_secs(64), 45, 0, 0, true));
        assert!(m.tick(t0 + Duration::from_secs(65), 45, 0, 0, true));
    }

    #[test]
    fn toggling_off_and_on_needs_a_fresh_sighting() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.observe(false, t0 + Duration::from_secs(1));
        let pause_end = t0 + Duration::from_secs(3600);
        m.pause(pause_end, t0 + Duration::from_secs(2));
        m.set_enabled(false, t0 + Duration::from_secs(3), Some(false));
        assert_eq!(m.phase(t0 + Duration::from_secs(3)), Phase::Disabled);
        assert_eq!(m.paused_remaining(t0 + Duration::from_secs(3)), None);
        assert!(!m.tick(t0 + Duration::from_secs(4000), 45, 0, 0, true));
        m.set_enabled(true, t0 + Duration::from_secs(4001), Some(false));
        assert_eq!(m.phase(t0 + Duration::from_secs(4001)), Phase::Searching);
        assert!(!m.tick(t0 + Duration::from_secs(5000), 45, 0, 0, true));
        m.set_enabled(true, t0 + Duration::from_secs(5001), Some(true));
        assert_eq!(m.phase(t0 + Duration::from_secs(5001)), Phase::Present);
    }

    #[test]
    fn a_pause_that_ran_out_while_locked_still_counts_after_unlocking() {
        let mut m = Machine::new(true);
        let t0 = at(0);
        m.observe(true, t0);
        m.pause(t0 + Duration::from_secs(60), t0 + Duration::from_secs(10));
        m.on_locked();
        m.on_unlock();
        assert_eq!(m.phase(t0 + Duration::from_secs(120)), Phase::Searching);
        m.observe(true, t0 + Duration::from_secs(121));
        assert_eq!(m.phase(t0 + Duration::from_secs(121)), Phase::Present);
        m.observe(false, t0 + Duration::from_secs(122));
        assert_eq!(m.phase(t0 + Duration::from_secs(122)), Phase::Lost);
    }
}
