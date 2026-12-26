use std::num::NonZeroU32;

/// How many flicks a second has. Every common frame rate and sound rate divides it.
pub const FLICKS_PER_SECOND: i64 = 705_600_000;

/// A moment, counted in flicks. It can be before zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(i64);

impl Time {
    /// The moment `flicks` after zero.
    #[must_use]
    pub const fn from_flicks(flicks: i64) -> Self {
        Self(flicks)
    }

    /// Flicks since zero.
    #[must_use]
    pub const fn flicks(self) -> i64 {
        self.0
    }

    /// Seconds since zero, rounded to what an `f64` can hold.
    #[must_use]
    pub fn seconds(self) -> f64 {
        self.0 as f64 / FLICKS_PER_SECOND as f64
    }

    /// How far into a repeating stretch of `length` this moment is, from 0 up to but not including 1.
    #[must_use]
    pub fn phase(self, length: Time) -> f64 {
        if length.0 <= 0 {
            return 0.0;
        }
        self.0.rem_euclid(length.0) as f64 / length.0 as f64
    }
}

/// Frames per second as a fraction, so that 29.97 is exactly 30000/1001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRate {
    pub(crate) frames: NonZeroU32,
    pub(crate) seconds: NonZeroU32,
}

impl Default for FrameRate {
    /// That of the cinema: 24.
    fn default() -> Self {
        let one = NonZeroU32::MIN;
        let (frames, seconds) = (one.saturating_add(23), one);
        Self { frames, seconds }
    }
}

impl FrameRate {
    /// `frames` in every `seconds`. `None` when either is zero.
    #[must_use]
    pub const fn new(frames: u32, seconds: u32) -> Option<Self> {
        match (NonZeroU32::new(frames), NonZeroU32::new(seconds)) {
            (Some(frames), Some(seconds)) => Some(Self { frames, seconds }),
            _ => None,
        }
    }

    /// The first moment that belongs to `frame`.
    #[must_use]
    pub fn start_of(self, frame: i64) -> Time {
        let flicks = i128::from(frame) * self.flicks_in_all_seconds();
        let frames = i128::from(self.frames.get());
        let whole = flicks.div_euclid(frames) + i128::from(flicks.rem_euclid(frames) != 0);
        Time(whole.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
    }

    /// The frame that is on screen at `time`.
    #[must_use]
    pub fn frame_at(self, time: Time) -> i64 {
        let frames = i128::from(time.0) * i128::from(self.frames.get());
        frames
            .div_euclid(self.flicks_in_all_seconds())
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }

    /// The frame that starts nearest to `time`, and of two equally near ones the later.
    #[must_use]
    pub fn nearest_frame(self, time: Time) -> i64 {
        let twice = 2 * i128::from(time.0) * i128::from(self.frames.get());
        let flicks = self.flicks_in_all_seconds();
        (twice + flicks)
            .div_euclid(2 * flicks)
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }

    /// How long this share of a frame is, to the nearest flick.
    #[must_use]
    pub fn share(self, share: f64) -> Time {
        let frame = self.flicks_in_all_seconds() as f64 / f64::from(self.frames.get());
        Time((share * frame + 0.5).floor() as i64)
    }

    fn flicks_in_all_seconds(self) -> i128 {
        i128::from(FLICKS_PER_SECOND) * i128::from(self.seconds.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const COMMON: [(u32, u32); 11] = [
        (24, 1),
        (25, 1),
        (30, 1),
        (48, 1),
        (50, 1),
        (60, 1),
        (120, 1),
        (24000, 1001),
        (30000, 1001),
        (60000, 1001),
        (120_000, 1001),
    ];

    #[test]
    fn common_rates_start_on_a_whole_flick() {
        for (frames, seconds) in COMMON {
            let rest = FLICKS_PER_SECOND * i64::from(seconds) % i64::from(frames);
            assert_eq!(rest, 0, "{frames}/{seconds}");
        }
    }

    #[test]
    fn a_frame_starts_where_the_editor_thinks_it_does() {
        // The same numbers are in packages/editor/tests/engine.test.ts.
        for (frames, seconds, starts) in [
            (24, 1, [0, 29_400_000, 382_229_400_000, 29_400_000_000_000]),
            (
                30_000,
                1001,
                [0, 23_543_520, 306_089_303_520, 23_543_520_000_000],
            ),
            (11, 1, [0, 64_145_455, 833_955_054_546, 64_145_454_545_455]),
        ] {
            let rate = FrameRate::new(frames, seconds).unwrap();
            let is = [0, 1, 13_001, 1_000_000].map(|n| rate.start_of(n).flicks());
            assert_eq!(is, starts, "{frames}/{seconds}");
        }
    }

    #[test]
    fn a_rate_of_zero_is_refused() {
        assert_eq!(FrameRate::new(0, 1), None);
        assert_eq!(FrameRate::new(24, 0), None);
    }

    #[test]
    fn phase_also_works_before_zero() {
        let ten = Time::from_flicks(10 * FLICKS_PER_SECOND);
        assert_eq!(Time::from_flicks(-FLICKS_PER_SECOND).phase(ten), 0.9);
        assert_eq!(ten.phase(ten), 0.0);
        assert_eq!(ten.phase(Time::default()), 0.0);
    }

    #[test]
    fn half_way_between_two_frames_the_later_one_is_nearest() {
        let film = FrameRate::new(24, 1).unwrap();
        let frame = FLICKS_PER_SECOND / 24;
        for (flicks, nearest) in [
            (0, 0),
            (frame / 2 - 1, 0),
            (frame / 2, 1),
            (frame + 1, 1),
            (-frame / 2, 0),
            (-frame / 2 - 1, -1),
        ] {
            assert_eq!(film.nearest_frame(Time(flicks)), nearest, "{flicks}");
        }
        assert_eq!(film.share(-0.5), Time(-frame / 2));
        let fast = FrameRate::new(u32::MAX, 1).unwrap();
        assert_eq!(fast.nearest_frame(Time(i64::MAX)), i64::MAX);
        assert_eq!(fast.nearest_frame(Time(i64::MIN)), i64::MIN);
    }

    proptest! {
        #[test]
        fn a_frame_starts_and_ends_where_it_says(
            rate in prop::sample::select(COMMON.to_vec()),
            frame in -10_000_000_i64..10_000_000,
        ) {
            let rate = FrameRate::new(rate.0, rate.1).unwrap();
            let start = rate.start_of(frame);
            prop_assert_eq!(rate.frame_at(start), frame);
            prop_assert_eq!(rate.frame_at(Time::from_flicks(start.flicks() - 1)), frame - 1);
        }

        #[test]
        fn odd_rates_do_not_lose_frames_either(
            frames in 1_u32..1000, seconds in 1_u32..1000, frame in -100_000_i64..100_000,
        ) {
            let rate = FrameRate::new(frames, seconds).unwrap();
            prop_assert_eq!(rate.frame_at(rate.start_of(frame)), frame);
        }
    }
}
