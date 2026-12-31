//! What of a film goes into a file.

use std::ops::Range;

use kino_document::ShotId;
use kino_math::{FrameRate, Time};

use crate::film::FilmFrames;
use crate::film::sounds::sample_at;

/// Some of the frames of a film. A file has them one after another, in the order of the film.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    rate: FrameRate,
    all: Vec<Range<i64>>,
}

impl Parts {
    /// The frames `within` that belong to one of these shots, or to any.
    ///
    /// # Errors
    /// When one of the shots is not in the film, or nothing of the film is left.
    pub fn of(
        film: &FilmFrames,
        shots: Option<&[ShotId]>,
        within: Range<i64>,
    ) -> Result<Self, String> {
        let is_seen = |id: &&ShotId| film.shots.iter().any(|shot| shot.shot == **id);
        if let Some(gone) = shots.and_then(|all| all.iter().find(|id| !is_seen(id))) {
            return Err(format!("the shot {gone} is not in the film"));
        }
        let mut all: Vec<Range<i64>> = Vec::new();
        for shot in &film.shots {
            if shots.is_some_and(|all| !all.contains(&shot.shot)) {
                continue;
            }
            let from = shot.first.max(within.start);
            let end = (shot.first + shot.frames).min(within.end);
            match all.last_mut() {
                _ if from >= end => {}
                Some(last) if last.end == from => last.end = end,
                _ => all.push(from..end),
            }
        }
        // A film without a frame is another thing to say.
        if all.is_empty() && film.frames > 0 {
            return Err("there is nothing of the film in this part".into());
        }
        Ok(Self {
            rate: film.rate,
            all,
        })
    }

    /// The same between two moments. The frame that is seen at the last one is in it too.
    ///
    /// # Errors
    /// As [`of`](Self::of).
    pub fn between(
        film: &FilmFrames,
        shots: Option<&[ShotId]>,
        [from, to]: [Option<Time>; 2],
    ) -> Result<Self, String> {
        let from = from.map_or(0, |t| film.rate.frame_at(t));
        let end = to.map_or(film.frames, |t| film.rate.frame_at(t).saturating_add(1));
        Self::of(film, shots, from..end)
    }

    /// Each part, by the numbers of its frames in the film.
    #[must_use]
    pub fn each(&self) -> &[Range<i64>] {
        &self.all
    }

    /// How many frames the file has.
    #[must_use]
    pub fn frames(&self) -> i64 {
        self.all.iter().map(|part| part.end - part.start).sum()
    }

    /// Each part, by the samples of the film that are heard with its pictures. It is as long as
    /// its pictures take in the file, so that nothing gets later from part to part.
    #[must_use]
    pub fn samples(&self, rate: u32) -> Vec<Range<i64>> {
        let sample = |frame| sample_at(self.rate.start_of(frame), rate);
        let mut before = 0;
        let each = self.all.iter().map(|part| {
            let end = before + part.end - part.start;
            let (from, long) = (sample(part.start), sample(end) - sample(before));
            before = end;
            from..from + long
        });
        each.collect()
    }

    /// Which frame of the film is the frame `n` of the file.
    #[must_use]
    pub fn at(&self, n: i64) -> Option<i64> {
        let mut left = n;
        for part in &self.all {
            let many = part.end - part.start;
            if (0..many).contains(&left) {
                return Some(part.start + left);
            }
            left -= many;
        }
        None
    }

    /// The frames of the file with which a part or a shot begins.
    #[must_use]
    pub fn cuts(&self, film: &FilmFrames) -> Vec<i64> {
        let mut all = Vec::new();
        let mut before = 0;
        for part in &self.all {
            all.push(before);
            let seen = film.shots.iter().filter(|shot| shot.frames > 0);
            let inside = seen.filter(|shot| part.start < shot.first && shot.first < part.end);
            all.extend(inside.map(|shot| before + shot.first - part.start));
            before += part.end - part.start;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use kino_math::FrameRate;

    use super::*;
    use crate::film::ShotFrames;

    fn film(lengths: &[i64]) -> (FilmFrames, Vec<ShotId>) {
        let rate = FrameRate::new(24, 1).unwrap();
        let mut first = 0;
        let shots = (0..).zip(lengths).map(|(n, frames)| {
            let is = ShotFrames {
                shot: ShotId::new(n, [1; 10]),
                start: rate.start_of(first),
                first,
                frames: *frames,
            };
            first += frames;
            is
        });
        let shots: Vec<_> = shots.collect();
        let ids = shots.iter().map(|shot| shot.shot).collect();
        let film = FilmFrames {
            rate,
            length: rate.start_of(first),
            frames: first,
            shots,
        };
        (film, ids)
    }

    #[test]
    fn a_part_has_the_frames_of_its_shots_in_their_order() {
        let (film, ids) = film(&[10, 0, 5, 20, 1]);
        let parts = |shots: &[usize], within| {
            let shots: Vec<_> = shots.iter().map(|at| ids[*at]).collect();
            let shots = Some(&shots[..]).filter(|shots| !shots.is_empty());
            Parts::of(&film, shots, within)
        };
        for (shots, within, is, cuts) in [
            (&[][..], 0..36, &[(0, 36)][..], &[0, 10, 15, 35][..]),
            (&[], 12..99, &[(12, 36)], &[0, 3, 23]),
            (&[3, 0], 0..36, &[(0, 10), (15, 35)], &[0, 10]),
            // Shots next to each other are one part, also around one that nobody sees.
            (&[2, 0, 2], 0..36, &[(0, 15)], &[0, 10]),
            (&[4, 0, 3], 4..16, &[(4, 10), (15, 16)], &[0, 6]),
        ] {
            let is: Vec<_> = is.iter().map(|(from, end)| *from..*end).collect();
            let parts = parts(shots, within).unwrap();
            assert_eq!((parts.each(), &parts.cuts(&film)[..]), (&is[..], cuts));
            let all: Vec<_> = is.into_iter().flatten().collect();
            assert_eq!(parts.frames(), all.len() as i64);
            for n in -1..=all.len() as i64 {
                let frame = usize::try_from(n).ok().and_then(|n| all.get(n));
                assert_eq!(parts.at(n), frame.copied());
            }
        }
        for (shots, within) in [
            (&[1][..], 0..36),
            (&[], 7..7),
            (&[], 36..99),
            (&[0], 10..36),
        ] {
            assert!(parts(shots, within).unwrap_err().contains("nothing"));
        }
        let other = Parts::of(&film, Some(&[ShotId::new(9, [1; 10])]), 0..36);
        assert!(other.unwrap_err().contains("is not in the film"));
        // The frame at the last moment is seen until the next one begins.
        let t = |n: i64, more: i64| Some(Time::from_flicks(n * 29_400_000 + more));
        for (ends, is) in [
            ([t(3, 0), t(5, 0)], 3..6),
            ([t(3, 29_399_999), t(5, 29_399_999)], 3..6),
            ([t(-3, 0), None], 0..36),
            ([None, t(99, 0)], 0..36),
        ] {
            assert_eq!(Parts::between(&film, None, ends).unwrap().each(), [is]);
        }
        assert!(Parts::between(&film, None, [t(5, 0), t(4, 0)]).is_err());
    }
}
