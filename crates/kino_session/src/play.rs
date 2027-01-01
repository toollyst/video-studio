use kino_document::FilmId;
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

/// Where in a film somebody is, and whether it plays from there. Knows neither the film nor a
/// clock: how many frames there are and what time it is comes with every call.
#[derive(Debug, Default)]
pub struct Play {
    film: Option<FilmId>,
    frame: i64,
    missed: i64,
    going: Option<Going>,
    range: Option<(FilmId, Range)>,
    again: bool,
}

/// The part of a film that somebody goes through again and again. An end that is `None` is that
/// of the film. The frame that is seen at the moment `to` is in it too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    /// The first moment.
    pub from: Option<Time>,
    /// The last one.
    pub to: Option<Time>,
}

#[derive(Debug)]
struct Going {
    rate: FrameRate,
    /// How many frames of the film go by in the time of one. Below zero it goes back.
    speed: f64,
    /// When it began, and with which frame. `None` until the clock is seen for the first time,
    /// so that whatever passes before that is not missed.
    since: Option<(Time, i64)>,
    /// How many frames after that one was shown last.
    shown: Option<i64>,
    /// How much earlier than its time the next frame may come, in hundredths of a frame.
    early: i64,
    /// The first and the last frame of what comes again and again.
    again: Option<(i64, i64)>,
    /// Whether something else began at that moment too, like its sounds, and does not wait.
    is_set: bool,
    /// What is still to do before its time begins to count, for whoever asks for that.
    rehearsal: Rehearsal,
}

/// What draws a film can need long for the first pictures of it. Then it begins when that is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rehearsal {
    /// The picture after the first one has to be drawn once.
    Next,
    /// That is on its way.
    Drawn,
    Over,
}

/// Which moment of the film comes when, for whoever plays its sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    /// When the frame `from` begins, by the clock. `None` as long as that can still be later: a
    /// film waits with its first picture until what draws it is ready.
    pub since: Option<Time>,
    /// This frame.
    pub from: i64,
    /// How many times as fast as the film it goes, below zero backwards.
    pub speed: f64,
    /// The first and the last frame of what comes again and again.
    pub again: Option<(i64, i64)>,
}

/// A frame may come up to half of one early.
const EARLY: std::ops::RangeInclusive<i64> = 10..=50;
/// So close to a change of the screen, in hundredths of a frame, a clock that trembles would show
/// one frame once and the next three times.
const CLOSE: i64 = 8;
/// When the second picture comes so much later than it should, what draws it was not ready. Then
/// the film begins with that, and nothing of it is left out.
const WAITS: i64 = FLICKS_PER_SECOND / 4;
/// What has drawn the first picture within this is ready for the next ones.
const SOON: i64 = FLICKS_PER_SECOND / 10;

impl Going {
    fn new(rate: FrameRate, speed: f64) -> Self {
        Self {
            rate,
            speed,
            since: None,
            shown: None,
            early: 38,
            again: None,
            is_set: false,
            rehearsal: Rehearsal::Next,
        }
    }

    /// The frame that comes `steps` after `from` in a film that ends with `last`.
    fn frame(&self, from: i64, steps: i64, last: i64) -> i64 {
        let back = self.speed < 0.0;
        // From behind it is the same film the other way around.
        let around = |frame: i64| if back { last - frame } else { frame };
        let is = around(from).saturating_add(steps);
        let Some((first, end)) = self.again else {
            return around(is.clamp(0, last));
        };
        let (first, end) = (
            around(first).min(around(end)),
            around(first).max(around(end)),
        );
        // Whoever begins behind it comes to the end of the film first.
        let until = if around(from) > end { last } else { end };
        around(if is <= until {
            is
        } else {
            first + (is - until - 1) % (end - first + 1)
        })
    }

    /// Moves away from where the screen changes just when a frame does. `into` is how far into a
    /// frame it is, in hundredths. Films and screens that never count alike come there from both
    /// sides, and stay where they are.
    fn lean(&mut self, into: i64) {
        self.early += i64::from(into < CLOSE) - i64::from(into >= 100 - CLOSE);
        if !EARLY.contains(&self.early) {
            // There is no better place on this side. So one frame stays longer or shorter, once.
            self.early = if self.early > 50 { 12 } else { 48 };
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
        if self.film == Some(film) && self.playing() {
            return self.stop();
        }
        self.shuttle(film, rate, frames, 1.0);
    }

    /// Plays the film from where it is so many times as fast, or backwards when that is below
    /// zero. It must not be zero.
    pub fn shuttle(&mut self, film: FilmId, rate: FrameRate, frames: i64, speed: f64) {
        let same = self.film == Some(film);
        if !same || (speed > 0.0 && self.frame >= frames - 1 && !self.playing()) {
            self.frame = 0;
        }
        if !same || !self.playing() {
            self.missed = 0;
        }
        let mut going = Going::new(rate, speed);
        if let Some(old) = self.going.as_ref().filter(|_| same) {
            // Who asks twice for the same, before it began, still waits for its pictures. Else
            // everything for them is there already.
            going.rehearsal = if old.speed == speed {
                old.rehearsal
            } else {
                Rehearsal::Over
            };
        }
        self.film = Some(film);
        self.going = Some(going);
    }

    /// Chooses a part of a film. As long as `set_again` is on, only that comes again and again.
    pub fn set_range(&mut self, film: FilmId, range: Range) {
        self.range = Some((film, range));
    }

    /// Whether it begins again at its end.
    pub fn set_again(&mut self, on: bool) {
        self.again = on;
    }

    /// The part of this film that was chosen.
    #[must_use]
    pub fn range(&self, film: Option<FilmId>) -> Range {
        let its = self.range.filter(|(of, _)| Some(*of) == film);
        its.map(|(_, range)| range).unwrap_or_default()
    }

    /// Whether it begins again at its end.
    #[must_use]
    pub fn again(&self) -> bool {
        self.again
    }

    /// How many times as fast it plays, below zero backwards, and zero when it does not.
    #[must_use]
    pub fn speed(&self) -> f64 {
        self.going.as_ref().map_or(0.0, |going| going.speed)
    }

    /// The first and the last frame of what comes again and again.
    fn repeats(&self, rate: FrameRate, last: i64) -> Option<(i64, i64)> {
        let Range { from, to } = self.range(self.film);
        let at = |t: Option<Time>, or| t.map_or(or, |t| rate.frame_at(t).clamp(0, last));
        // The film can have become so short that nothing of the part is left. Then it is all of it.
        let gone = from.is_some_and(|from| rate.frame_at(from) > last);
        let first = if gone { 0 } else { at(from, 0) };
        let end = if gone { last } else { at(to, last) };
        self.again.then_some((first.min(end), end))
    }

    /// Goes to a frame the film has, and plays on from there when it plays. Another film than
    /// the one before does not play.
    pub fn seek(&mut self, film: FilmId, frame: i64) {
        if self.film != Some(film) {
            (self.missed, self.going) = (0, None);
        }
        self.film = Some(film);
        self.frame = frame;
        self.going = self
            .going
            .take()
            .map(|going| Going::new(going.rate, going.speed));
    }

    /// Stops where it is.
    pub fn stop(&mut self) {
        self.going = None;
    }

    /// Looks at the clock. `frames` is how many the film has now, at least one. Gives nothing
    /// as long as what is on screen stays.
    ///
    /// The time of the film is always the real one: when there was no time to show a frame, it
    /// is left out and counted as missed. Only where nothing is ready yet it waits with the first.
    pub fn tick(&mut self, rate: FrameRate, frames: i64, now: Time) -> Option<Tick> {
        let last = frames - 1;
        let again = self.repeats(rate, last);
        let going = self.going.as_mut()?;
        if going.rate != rate {
            // The same moment of the film has another number now.
            self.frame = rate.nearest_frame(going.rate.start_of(self.frame));
            *going = Going::new(rate, going.speed);
        }
        let (speed, one) = (going.speed.abs(), rate.start_of(1).flicks());
        let start = |steps| rate.start_of(steps).flicks();
        let (since, from) = *going.since.get_or_insert((now, self.frame));
        let first = Time::from_flicks(now.flicks().saturating_sub(one));
        let waits = first.flicks().saturating_sub(since.flicks()) > WAITS;
        // It only began to play when something moves.
        let since = if going.shown == Some(0) && waits && !going.is_set {
            going.since = Some((first, from));
            first
        } else {
            since
        };
        let passed = now.flicks().saturating_sub(since.flicks()).max(0);
        let mut passed = if speed == 1.0 {
            passed
        } else {
            (passed as f64 * speed) as i64
        };
        let mut from = from.min(last);
        if again != going.again || (again.is_some() && self.frame > last) {
            // It goes on from the frame that is there, and that began when it did.
            if let Some(shown) = going.shown {
                let begun = start(shown);
                let before = Time::from_flicks((begun as f64 / speed) as i64);
                passed = (passed - begun).max(0);
                from = self.frame.min(last);
                let since = since.flicks().saturating_add(before.flicks());
                going.since = Some((Time::from_flicks(since), from));
                going.shown = (from == self.frame).then_some(0);
            }
            going.again = again;
        }
        let shown = going.shown;
        // How many steps there are to the end.
        let left = if going.speed < 0.0 { from } else { last - from };
        let ends = again.is_none() && passed >= start(left + 1);
        let steps = match shown {
            _ if ends => left,
            None => 0,
            Some(shown) => {
                // A screen and a film never count alike. So the next frame may come a little
                // early, and only when it is later than a whole one is it left out.
                let at = |time| rate.frame_at(Time::from_flicks(time));
                let early = passed.saturating_add(one * going.early / 100);
                let (due, soon) = (at(passed), at(early));
                going.lean((early - start(soon)) * 100 / one);
                let steps = soon.min(due.max(shown + 1)).max(shown);
                if again.is_some() {
                    steps
                } else {
                    steps.min(left)
                }
            }
        };
        let frame = going.frame(from, steps, last);
        let show = (shown.is_none() || frame != self.frame).then_some(frame);
        if shown != Some(steps) {
            // No screen shows them all when it goes faster than the film.
            let left_out = shown.map_or(0, |shown| steps - shown - 1);
            self.missed += if speed > 1.0 { 0 } else { left_out.max(0) };
            self.frame = frame;
            going.shown = Some(steps);
        }
        if ends {
            self.stop();
        }
        (ends || show.is_some()).then_some(Tick { show })
    }

    /// Whether its first picture is there and its time does not count yet, because somebody
    /// rehearses it.
    #[must_use]
    pub fn rehearses(&self) -> bool {
        let is = |it: &Going| it.shown == Some(0) && it.rehearsal != Rehearsal::Over;
        self.going.as_ref().is_some_and(is)
    }

    /// The frame that comes after the first one, once. Nothing when the first one was done so soon
    /// that the next one will be too. `frames` is how many the film has.
    pub fn rehearse(&mut self, rate: FrameRate, frames: i64, now: Time) -> Option<i64> {
        let (at, again) = (self.frame, self.repeats(rate, frames - 1));
        let going = self.going.as_mut()?;
        if std::mem::replace(&mut going.rehearsal, Rehearsal::Drawn) != Rehearsal::Next {
            return None;
        }
        let (since, _) = going.since?;
        if now.flicks().saturating_sub(since.flicks()) < SOON {
            return None;
        }
        let back = going.speed < 0.0;
        let left = if back { at } else { frames - 1 - at };
        let next = Going {
            again,
            ..Going::new(rate, going.speed)
        };
        (left > 0 || again.is_some()).then(|| next.frame(at, 1, frames - 1))
    }

    /// Everything is ready, and the time of the film begins to count now.
    pub fn rehearsed(&mut self, now: Time) {
        if let Some(going) = self.going.as_mut() {
            going.rehearsal = Rehearsal::Over;
            going.since = Some((now, self.frame));
        }
    }

    /// The film begins with the frame it is at, at this moment and not before. Nothing happens
    /// when it does not play, or went on already.
    pub fn begin_at(&mut self, moment: Time) {
        let begins = self.going.as_mut();
        if let Some(going) = begins.filter(|it| it.shown.is_none_or(|shown| shown == 0)) {
            going.since = Some((moment, self.frame));
            going.is_set = true;
        }
    }

    /// What it began together with turns out to be so much later than somebody thought.
    pub fn later(&mut self, by: Time) {
        let begun = self.going.as_mut().filter(|it| it.is_set);
        if let Some((since, _)) = begun.and_then(|it| it.since.as_mut()) {
            *since = Time::from_flicks(since.flicks().saturating_add(by.flicks()));
        }
    }

    /// Which moment of the film comes when, as long as it plays. It stays the same until somebody
    /// does something with it. `frames` is how many the film has now, at least one.
    #[must_use]
    pub fn course(&self, rate: FrameRate, frames: i64) -> Option<Course> {
        let going = self.going.as_ref()?;
        let is_sure = going.is_set || going.shown.is_some_and(|shown| shown > 0);
        Some(Course {
            since: going.since.filter(|_| is_sure).map(|(since, _)| since),
            from: going.since.map_or(self.frame, |(_, from)| from),
            speed: going.speed,
            // Before its first picture nobody asked for that yet.
            again: match going.shown {
                Some(_) => going.again,
                None => self.repeats(rate, frames - 1),
            },
        })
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
