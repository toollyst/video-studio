//! Time that is put into a scene, or taken out of it, and where all that has a moment comes then.
//!
//! Up to that moment everything is as it was. Something that was on its way then takes longer to
//! come to where it goes next, or less long.

pub(crate) mod keys;
pub(crate) mod shot;
pub(crate) mod way;

use kino_math::{FLICKS_PER_SECOND, Time};

/// What is no further apart than this is at the same moment for everybody: less than a
/// millisecond.
pub const BRIEF: i64 = FLICKS_PER_SECOND / 1000 - 1;

/// What happens to the time of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// At `t` so much more of it comes.
    In {
        /// Up to here it is as it was.
        t: Time,
        /// More than 0.
        long: Time,
    },
    /// What lies between two moments goes away.
    Out {
        /// Up to here it is as it was.
        from: Time,
        /// What comes here comes at `from` then.
        to: Time,
        /// So much less than from the one to the other. In that time it jumps from what it was to
        /// what it is then. It is 0 as long as nobody needs it.
        jump: i64,
    },
}

/// Where something comes that stands for a while, or only passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Comes {
    /// From when until when it is there.
    There([Time; 2]),
    /// Nobody comes there any more.
    Gone,
}

fn later(t: Time, by: i64) -> Time {
    Time::from_flicks(t.flicks().saturating_add(by))
}

fn far(from: Time, to: Time) -> i64 {
    to.flicks().saturating_sub(from.flicks())
}

impl Gap {
    /// All from the first moment to the second one goes away.
    #[must_use]
    pub fn out(from: Time, to: Time) -> Self {
        Self::Out { from, to, jump: 0 }
    }

    /// The same, but with a moment at the end of what stays in which something can jump.
    fn that_jumps(&self) -> Self {
        match *self {
            Self::Out { from, to, jump: 0 } => Self::Out {
                from: later(from, -BRIEF - 1),
                to,
                jump: BRIEF + 1,
            },
            is => is,
        }
    }

    /// Up to here all is as it was.
    #[must_use]
    pub fn begins(&self) -> Time {
        match self {
            Self::In { t, .. } => *t,
            Self::Out { from, .. } => *from,
        }
    }

    /// How much later all comes that is behind it. Below 0 it is earlier.
    #[must_use]
    pub fn by(&self) -> i64 {
        match self {
            Self::In { long, .. } => long.flicks(),
            Self::Out { from, to, jump } => far(*to, *from).saturating_add(*jump),
        }
    }

    /// Where a moment comes. What is just where the gap is stays there, and so does all that is
    /// taken out.
    #[must_use]
    pub fn at(&self, t: Time) -> Time {
        let begins = self.begins();
        if t <= begins {
            return t;
        }
        later(t, self.by()).max(begins)
    }

    /// The same for something that is one thing from `from` to `to`, such as the moments of a path
    /// at which it stands somewhere, each later than the one before. What is there at the very
    /// beginning and in the end stays.
    pub(crate) fn of_all(&self, all: &[[Time; 2]]) -> Vec<Comes> {
        let last = all.len().saturating_sub(1);
        let one = |(at, [comes, goes]): (usize, &[Time; 2])| match self {
            Self::In { t, long } => {
                let is_at = far(*t, *comes).saturating_abs() <= BRIEF;
                let begins = at == 0 && comes == goes && is_at;
                if begins || far(*t, *comes) > BRIEF {
                    return Comes::There([*comes, *goes].map(|t| later(t, long.flicks())));
                }
                let stands = goes > comes && far(*goes, *t) <= BRIEF;
                let more = if stands { long.flicks() } else { 0 };
                Comes::There([*comes, later(*goes, more)])
            }
            Self::Out { from, to, .. } => {
                let inside = far(*from, *comes) > BRIEF && far(*goes, *to) > BRIEF;
                if inside && at != 0 && at != last {
                    return Comes::Gone;
                }
                Comes::There([*comes, *goes].map(|t| self.at(t)))
            }
        };
        all.iter().enumerate().map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(flicks: i64) -> Time {
        Time::from_flicks(flicks * FLICKS_PER_SECOND)
    }

    #[test]
    fn what_is_behind_comes_later_and_what_is_before_stays() {
        let (t, long) = (time(2), time(3));
        let gap = Gap::In { t, long };
        let is = [1, 2, 3].map(|t| gap.at(time(t)));
        assert_eq!(is, [1, 2, 6].map(time));
        let gap = Gap::out(time(2), time(4));
        let is = [1, 2, 3, 4, 5].map(|t| gap.at(time(t)));
        assert_eq!(is, [1, 2, 2, 2, 3].map(time));
    }

    #[test]
    fn what_stands_there_stands_longer_and_what_begins_there_begins_later() {
        let gap = Gap::In {
            t: time(2),
            long: time(3),
        };
        let all = |all: &[[i64; 2]]| {
            let all: Vec<_> = all.iter().map(|two| two.map(time)).collect();
            let there = |is| match is {
                Comes::There(two) => Some(two.map(|t| t.flicks() / FLICKS_PER_SECOND)),
                Comes::Gone => None,
            };
            move |gap: Gap| gap.of_all(&all).into_iter().map(there).collect::<Vec<_>>()
        };
        let some = |two: &[[i64; 2]]| two.iter().copied().map(Some).collect::<Vec<_>>();
        assert_eq!(all(&[[2, 2], [5, 5]])(gap), some(&[[5, 5], [8, 8]]));
        assert_eq!(
            all(&[[0, 0], [2, 2], [5, 5]])(gap),
            some(&[[0, 0], [2, 2], [8, 8]])
        );
        assert_eq!(
            all(&[[0, 0], [1, 3], [5, 5]])(gap),
            some(&[[0, 0], [1, 6], [8, 8]])
        );
        let gap = Gap::out(time(2), time(4));
        let is = all(&[[0, 0], [2, 2], [3, 3], [4, 4], [6, 6]])(gap);
        let wanted = [Some([0, 0]), Some([2, 2]), None, Some([2, 2]), Some([4, 4])];
        assert_eq!(is, wanted);
        assert_eq!(all(&[[0, 0], [3, 3]])(gap), some(&[[0, 0], [2, 2]]));
        assert_eq!(
            all(&[[0, 0], [1, 5], [6, 6]])(gap),
            some(&[[0, 0], [1, 3], [4, 4]])
        );
    }
}
