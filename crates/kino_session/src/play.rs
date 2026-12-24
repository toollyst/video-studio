use kino_document::FilmId;
use kino_math::{FrameRate, Time};

/// Where in a film somebody is, and whether it plays from there. Knows neither the film nor a
/// clock: how many frames there are and what time it is comes with every call.
#[derive(Debug, Default)]
pub struct Play {
    film: Option<FilmId>,
    frame: i64,
    missed: i64,
    going: Option<Going>,
}

#[derive(Debug)]
struct Going {
    rate: FrameRate,
    /// When it began, and with which frame. `None` until the clock is seen for the first time,
    /// so that whatever passes before that is not missed.
    since: Option<(Time, i64)>,
    /// The frame that was shown last.
    shown: Option<i64>,
}

impl Going {
    fn new(rate: FrameRate) -> Self {
        Self {
            rate,
            since: None,
            shown: None,
        }
    }
}

/// What comes of a look at the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    /// The frame to show now. `None` when it only stopped.
    pub show: Option<i64>,
}

impl Play {
    /// Plays the film from where it is, or stops there. At its end, and in another film than
    /// the one before, it begins with the first frame.
    pub fn toggle(&mut self, film: FilmId, rate: FrameRate, frames: i64) {
        let same = self.film == Some(film);
        if same && self.playing() {
            return self.stop();
        }
        if !same || self.frame >= frames - 1 {
            self.frame = 0;
        }
        self.film = Some(film);
        self.missed = 0;
        self.going = Some(Going::new(rate));
    }

    /// Goes to a frame the film has, and plays on from there when it plays. Another film than
    /// the one before does not play.
    pub fn seek(&mut self, film: FilmId, frame: i64) {
        if self.film != Some(film) {
            *self = Self::default();
        }
        self.film = Some(film);
        self.frame = frame;
        self.going = self.going.take().map(|going| Going::new(going.rate));
    }

    /// Stops where it is.
    pub fn stop(&mut self) {
        self.going = None;
    }

    /// Looks at the clock. `frames` is how many the film has now, at least one. Gives nothing
    /// as long as what is on screen stays.
    ///
    /// The time of the film is always the real one: when there was no time to show a frame, it
    /// is left out and counted as missed.
    pub fn tick(&mut self, rate: FrameRate, frames: i64, now: Time) -> Option<Tick> {
        let going = self.going.as_mut()?;
        if going.rate != rate {
            // The same moment of the film has another number now.
            self.frame = rate.nearest_frame(going.rate.start_of(self.frame));
            *going = Going::new(rate);
        }
        let (since, from) = *going.since.get_or_insert((now, self.frame));
        let start = |frame| rate.start_of(frame).flicks();
        let passed = now.flicks().saturating_sub(since.flicks()).max(0);
        let time = start(from).saturating_add(passed);
        let (last, shown) = (frames - 1, going.shown);
        let ends = time >= start(frames);
        let frame = match shown {
            _ if ends => last,
            None => from.min(last),
            Some(shown) => {
                // A screen and a film never count alike. So the next frame may come up to half
                // of one early, and only when it is later than a whole one is it left out.
                let half = (start(from + 1) - start(from)) / 2;
                let at = |time| rate.frame_at(Time::from_flicks(time));
                let (due, soon) = (at(time), at(time.saturating_add(half)));
                soon.min(due.max(shown + 1)).max(shown).min(last)
            }
        };
        let show = (shown != Some(frame)).then_some(frame);
        if let Some(frame) = show {
            let left_out = shown.map_or(0, |shown| frame - shown - 1);
            self.missed += left_out.max(0);
            self.frame = frame;
            going.shown = show;
        }
        if ends {
            self.stop();
        }
        (ends || show.is_some()).then_some(Tick { show })
    }

    /// The film that was played or gone through last.
    #[must_use]
    pub fn film(&self) -> Option<FilmId> {
        self.film
    }

    /// The number of the frame it is at.
    #[must_use]
    pub fn frame(&self) -> i64 {
        self.frame
    }

    /// How many frames were left out since it began to play.
    #[must_use]
    pub fn missed(&self) -> i64 {
        self.missed
    }

    /// Whether it plays and has shown nothing yet.
    #[must_use]
    pub fn begins(&self) -> bool {
        self.going.as_ref().is_some_and(|it| it.shown.is_none())
    }

    /// Whether it plays.
    #[must_use]
    pub fn playing(&self) -> bool {
        self.going.is_some()
    }
}
