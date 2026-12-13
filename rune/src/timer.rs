use std::time::{Duration, Instant};

pub struct Timer {
    pub minutes: Option<u32>,
    pub laps: Vec<Duration>,
    elapsed: Duration,
    started: Option<Instant>,
}

impl Timer {
    pub fn new(minutes: Option<u32>) -> Self {
        Self {
            minutes,
            laps: Vec::new(),
            elapsed: Duration::ZERO,
            started: None,
        }
    }

    fn elapsed_at(&self, now: Instant) -> Duration {
        self.elapsed
            + self
                .started
                .map_or(Duration::ZERO, |time| now.saturating_duration_since(time))
    }

    pub fn running(&self) -> bool {
        self.started.is_some()
    }

    pub fn seconds(&self, now: Instant) -> u64 {
        let elapsed = self.elapsed_at(now).as_secs();
        match self.minutes {
            Some(minutes) => (minutes as u64 * 60).saturating_sub(elapsed),
            None => elapsed,
        }
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.running() {
            self.elapsed = self.elapsed_at(now);
            self.started = None;
        } else {
            if self.minutes.is_some() && self.seconds(now) == 0 {
                self.reset();
            }
            self.started = Some(now);
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Duration> {
        if !self.running() {
            return None;
        }
        if self.minutes.is_some() && self.seconds(now) == 0 {
            self.toggle(now);
            return None;
        }
        Some(self.next_tick(now))
    }

    pub fn next_tick(&self, now: Instant) -> Duration {
        if self.minutes.is_some() && self.seconds(now) == 0 {
            return Duration::ZERO;
        }
        Duration::from_secs(1) - Duration::from_nanos(self.elapsed_at(now).subsec_nanos() as u64)
    }

    pub fn record_lap(&mut self, now: Instant) {
        if self.minutes.is_none() && self.running() {
            self.laps.insert(0, self.elapsed_at(now));
            self.laps.truncate(3);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.minutes);
    }

    pub fn status(&self, now: Instant) -> &'static str {
        if self.running() {
            "RUNNING"
        } else if self.minutes.is_some() && self.seconds(now) == 0 {
            "FINISHED"
        } else if self.elapsed.is_zero() {
            "READY"
        } else {
            "PAUSED"
        }
    }
}

pub fn digits(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_preserves_fractional_time_when_paused() {
        let start = Instant::now();
        let mut clock = Timer::new(Some(25));
        clock.toggle(start);
        clock.toggle(start + Duration::from_millis(1750));
        let resume = start + Duration::from_secs(100);
        assert_eq!(clock.seconds(resume), 1499);
        clock.toggle(resume);
        assert_eq!(clock.tick(resume), Some(Duration::from_millis(250)));
        let end = resume + Duration::from_secs(1500);
        assert_eq!(clock.tick(end), None);
        assert_eq!(clock.status(end), "FINISHED");
        clock.toggle(end);
        assert_eq!(clock.seconds(end), 1500);
    }

    #[test]
    fn stopwatch_keeps_latest_three_splits() {
        let start = Instant::now();
        let mut watch = Timer::new(None);
        watch.toggle(start);
        for n in 1..=4 {
            watch.record_lap(start + Duration::from_secs(n));
        }
        assert_eq!(watch.laps.len(), 3);
        assert_eq!(watch.laps[0].as_secs(), 4);
        watch.reset();
        assert_eq!(watch.seconds(start), 0);
        assert!(watch.laps.is_empty());
    }
}
