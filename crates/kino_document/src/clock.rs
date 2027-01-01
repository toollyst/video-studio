//! Which moment it is for one placement whose time goes on differently than that of its scene.
//!
//! All of it is counted in whole flicks. What is wrong in a clock counts as if it was not there.

use kino_math::{FrameRate, Time};

use crate::records::Speed;
use crate::scene_records::{Clock, Hold, Stepped};

impl Clock {
    /// Whether it says nothing, so that its time is that of the scene.
    #[must_use]
    pub fn is_usual(&self) -> bool {
        let (above, below) = self.speed();
        let shifted = self.shift != Time::default();
        above == below && !shifted && self.hold.is_empty() && self.step.is_empty()
    }

    /// The clock of something in something else that has one too: what is the time of the scene
    /// for it is that one's own. When both hold still somewhere, its own times of that are left
    /// out, and so is what lets it move only every so many frames.
    #[must_use]
    pub fn within(&self, outer: &Self) -> Self {
        if outer.is_usual() {
            return self.clone();
        }
        if self.is_usual() {
            return outer.clone();
        }
        let ((a, b), (c, d)) = (self.speed(), outer.speed());
        let (above, below) = (a * c, b * d);
        let common = divides_both(above, below);
        let (Ok(above), Ok(below)) = ((above / common).try_into(), (below / common).try_into())
        else {
            return outer.clone();
        };
        // One that stands still does so at its own beginning, however late that is.
        let later = if c == 0 {
            0
        } else {
            rounded(flicks(self.shift) * d * c.signum(), c.abs())
        };
        Self {
            shift: within(flicks(outer.shift) + later),
            rate: Speed(above, below),
            hold: outer.hold.clone(),
            step: outer.step.clone(),
            ..outer.clone()
        }
    }

    /// Whether its time never goes on.
    #[must_use]
    pub fn stands_still(&self) -> bool {
        self.rate.0 == 0
    }

    /// Whether its time runs back.
    #[must_use]
    pub fn runs_back(&self) -> bool {
        self.rate.0 < 0
    }

    /// How many times as fast as the scene it goes, whichever way.
    #[must_use]
    pub fn times(&self) -> f64 {
        (f64::from(self.rate.0) / f64::from(self.rate.1.max(1))).abs()
    }

    /// The same at `t` of the scene: nothing while it holds still. That it moves only every so
    /// many frames makes no difference, because in between it is just as fast.
    #[must_use]
    pub fn times_at(&self, t: Time) -> f64 {
        if self.is_usual() || !self.passed(self.frame(flicks(t))).1 {
            return self.times();
        }
        0.0
    }

    /// Its own moment at `t` of the scene. While that goes on this one never turns around: it is
    /// always later or the same, or always earlier or the same when its time runs back.
    #[must_use]
    pub fn own(&self, t: Time) -> Time {
        if self.is_usual() {
            return t;
        }
        self.passed(self.frame(flicks(t))).0
    }

    /// The same without what lets it move only every so many frames.
    #[must_use]
    pub fn own_between(&self, t: Time) -> Time {
        if self.is_usual() {
            return t;
        }
        self.passed(flicks(t)).0
    }

    /// The moment of the scene that is shown at `t`: an earlier one while it waits for a frame.
    #[must_use]
    pub fn shown_at(&self, t: Time) -> Time {
        within(self.frame(flicks(t)))
    }

    /// The first moment of the scene at which it has come to its own moment `own`, whatever the
    /// frames say. `None` when its time stands still.
    #[must_use]
    pub fn seen_at(&self, own: Time) -> Option<Time> {
        if self.is_usual() || self.stands_still() {
            return (!self.stands_still()).then_some(own);
        }
        let back = self.runs_back();
        let there = |t| match self.own_between(t) {
            is if back => is <= own,
            is => is >= own,
        };
        Some(Time::from_flicks(first(there)))
    }

    /// From when on and until when in the scene its own moment is one of these. The first number
    /// is not below the second one when it never is.
    #[must_use]
    pub fn during(&self, [from, until]: [Time; 2]) -> [i64; 2] {
        if self.is_usual() {
            return [from, until].map(Time::flicks);
        }
        if self.runs_back() {
            [until, from].map(|end| first(|t| self.own(t) < end))
        } else {
            [from, until].map(|end| first(|t| self.own(t) >= end))
        }
    }

    fn speed(&self) -> (i128, i128) {
        (self.rate.0.into(), self.rate.1.max(1).into())
    }

    /// The moment of the scene that it shows at `t`: that of the last frame it moved in. Of two
    /// that say so the one further down counts, and nothing goes back to before that ended.
    fn frame(&self, t: i128) -> i128 {
        let mut ended = i128::MIN;
        for Stepped {
            range, every, fps, ..
        } in self.step.iter().rev()
        {
            let Some(rate) = FrameRate::new(fps[0], fps[1]).filter(|_| *every > 0) else {
                continue;
            };
            let (from, end) =
                range.map_or((0, i128::MAX), |[from, end]| (flicks(from), flicks(end)));
            if end <= from {
                continue;
            }
            if end <= t {
                ended = ended.max(end);
            } else if range.is_none() || from <= t {
                // The frames of most rates begin on a flick, and those of others up to one later.
                let frame = rate.frame_at(within(t - from + 1));
                let moved = frame.saturating_sub(frame.rem_euclid(*every));
                return (from + flicks(rate.start_of(moved))).max(ended);
            }
        }
        t
    }

    /// Its own moment when the scene is at `t`, after all it held still for, and whether it does
    /// that now.
    fn passed(&self, t: i128) -> (Time, bool) {
        let (above, below) = self.speed();
        let own = |x: i128| within(rounded(x * above, below));
        let mut x = t - flicks(self.shift);
        let holds = self.hold.iter().filter(|hold| hold.len > Time::default());
        let holds = holds.filter_map(|hold| Some((self.reaches(hold)?, flicks(hold.len))));
        let mut holds: Vec<_> = holds.collect();
        kino_math::sort_by(&mut holds, |a, b| a.0.cmp(&b.0));
        for (begins, len) in holds {
            if x < begins {
                break;
            }
            if x < begins + len {
                return (own(begins), true);
            }
            x -= len;
        }
        (own(x), false)
    }

    /// How long after its beginning it comes to where it holds still, without any other of them.
    fn reaches(&self, hold: &Hold) -> Option<i128> {
        let (above, below) = self.speed();
        let twice = 2 * flicks(hold.at);
        match above.signum() {
            0 => None,
            1 => Some(-(-below * (twice - 1)).div_euclid(2 * above)),
            _ => Some((-below * (twice + 1)).div_euclid(-2 * above) + 1),
        }
    }
}

/// The first moment from which on `there` is so, or the last one there is.
fn first(there: impl Fn(Time) -> bool) -> i64 {
    let (mut from, mut to) = (i128::from(i64::MIN), i128::from(i64::MAX));
    while from < to {
        let middle = (from + to).div_euclid(2);
        if there(within(middle)) {
            to = middle;
        } else {
            from = middle + 1;
        }
    }
    within(from).flicks()
}

/// The largest number that divides both.
fn divides_both(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

/// To the nearest whole number, and from the middle between two to the larger one.
fn rounded(above: i128, below: i128) -> i128 {
    (2 * above + below).div_euclid(2 * below)
}

fn flicks(time: Time) -> i128 {
    time.flicks().into()
}

fn within(flicks: i128) -> Time {
    Time::from_flicks(flicks.clamp(i64::MIN.into(), i64::MAX.into()) as i64)
}
