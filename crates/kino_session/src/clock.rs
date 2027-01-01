use kino_math::{FLICKS_PER_SECOND, Time};

/// What time it is for a film that plays. A sound device counts it when there is one, because a
/// picture can wait for a sound, but no ear overlooks a sound that waits.
///
/// What a device says trembles, and comes only now and then. In between this goes on by itself,
/// by the clock of the computer, and comes closer to the device little by little. Without a
/// device it is the clock of the computer. It never goes back, and goes on without a leap when a
/// device comes or goes.
#[derive(Debug)]
pub struct Clock {
    /// What time it was here at that time of the computer, and how fast it goes since.
    time: i64,
    now: i64,
    rate: f64,
    /// What to add to the time of the device. `None` without one.
    ahead: Option<i64>,
    /// How often it said something, up to `KNOWN`.
    heard: i64,
    /// How often in a row the device was far off, and below zero when it was late.
    off: i8,
    /// What was said last.
    said: i64,
}

/// Nothing trembles that far. After so many in a row it is a device that really stopped.
const FAR: i64 = FLICKS_PER_SECOND * 3 / 100;
const REALLY: i8 = 3;
/// What it says at first can be wrong too. So its time is the middle of the first ones.
const KNOWN: i64 = 10;
/// How much of what is wrong is put right each time, in the time and in how fast it goes. With
/// these it comes as close as it can without swinging around the right one.
const CLOSER: f64 = 0.1;
const FASTER: f64 = 0.005;
/// No device counts more wrongly than this.
const WRONG: f64 = 0.01;

impl Default for Clock {
    fn default() -> Self {
        Self {
            time: 0,
            now: 0,
            rate: 1.0,
            ahead: None,
            heard: 0,
            off: 0,
            said: 0,
        }
    }
}

impl Clock {
    /// What time it is when the clock of the computer says `now`.
    pub fn at(&mut self, now: Time) -> Time {
        self.said = self.said.max(self.guess(now));
        Time::from_flicks(self.said)
    }

    /// The device said that what is heard at `now` is this moment of its own time. `None` when
    /// there is no device any more.
    pub fn heard(&mut self, device: Option<Time>, now: Time) {
        let guess = self.guess(now);
        let passed = now.flicks().saturating_sub(self.now);
        let known = device.zip(self.ahead);
        let Some((device, ahead)) = known else {
            self.ahead = device.map(|device| guess.saturating_sub(device.flicks()));
            self.heard = 1;
            return self.goes_on(guess, now, 1.0);
        };
        if passed <= 0 {
            return;
        }
        let wrong = (device.flicks().saturating_add(ahead)).saturating_sub(guess);
        if wrong.saturating_abs() <= FAR && self.heard < KNOWN {
            self.heard += 1;
            self.ahead = Some(ahead.saturating_sub(wrong / self.heard));
            return;
        }
        if wrong.saturating_abs() <= FAR {
            self.off = 0;
            let rate = self.rate + FASTER * wrong as f64 / passed as f64;
            let closer = (CLOSER * wrong as f64) as i64;
            return self.goes_on(guess + closer, now, rate);
        }
        let side = wrong.signum() as i8;
        self.off = if self.off.signum() == side {
            self.off + side
        } else {
            side
        };
        if self.off.abs() >= REALLY {
            self.goes_on(guess.saturating_add(wrong), now, 1.0);
        }
    }

    /// What the device counts when it is this time here, and the other way around. `None` without
    /// a device.
    #[must_use]
    pub fn ahead(&self) -> Option<Time> {
        self.ahead.map(Time::from_flicks)
    }

    /// Whether a device counts.
    #[must_use]
    pub fn has_device(&self) -> bool {
        self.ahead.is_some()
    }

    fn goes_on(&mut self, time: i64, now: Time, rate: f64) {
        self.time = time;
        self.now = now.flicks();
        self.rate = rate.clamp(1.0 - WRONG, 1.0 + WRONG);
        self.off = 0;
    }

    fn guess(&self, now: Time) -> i64 {
        let passed = now.flicks().saturating_sub(self.now);
        // Only what differs is calculated, so that nothing is lost after many days.
        let more = passed as f64 * (self.rate - 1.0);
        self.time.saturating_add(passed).saturating_add(more as i64)
    }
}
