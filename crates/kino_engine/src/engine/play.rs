//! Playing a film. It changes nothing in the project and leaves no step to take back.

use std::sync::Arc;

use kino_commands::Refusal;
use kino_commands::others::{Loop, Seek, SetRange, Shuttle, Toggle};
use kino_document::{Field, FilmId, Is, Json, Playing, Project};
use kino_evaluate::{FilmFrames, FilmMoment};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_session::{Play, Range};

use super::Engine;
use crate::answer::{line, refused};
use crate::ask::read;
use crate::film::{frames_of, shown};
use crate::outline::{object, or_nothing, text};

#[cfg(test)]
#[path = "play_tests.rs"]
pub(super) mod tests;

/// What a film that plays shows next. Nothing when it only stopped.
struct Played(Option<FilmMoment>);

impl Engine {
    /// Starts, moves or stops the film that plays, and says how it is then. That is no change
    /// of the project, so it is in no history. Both are JSON: see `run`.
    pub fn play(&mut self, command: &str) -> String {
        let speeds = self.project.usual.work().play.clone();
        let done = run(&mut self.play, &speeds, command, |film| {
            let look = |project: &Project, _: &[_]| frames_of(project, film).map(|(_, all)| all);
            self.drag.look(Arc::make_mut(&mut self.project), look)
        });
        line(&done.unwrap_or_else(refused))
    }

    /// What a sound device counts at `now`, or `None` when none counts. As long as one does, a
    /// film that plays stays with what is heard, however that and the computer count apart.
    pub fn heard(&mut self, device: Option<Time>, now: Time) {
        let before = self.clock.ahead();
        self.clock.heard(device, now);
        // It is the same moment of the device at which its sounds began.
        if let Some((before, after)) = before.zip(self.clock.ahead()) {
            let by = after.flicks().saturating_sub(before.flicks());
            self.play.later(Time::from_flicks(by));
        }
    }

    /// The film that is about to play begins when what the device counts then is heard.
    /// Without a device nothing happens.
    pub fn begin_at(&mut self, device: Time) {
        if let Some(ahead) = self.clock.ahead() {
            let moment = device.flicks().saturating_add(ahead.flicks());
            self.play.begin_at(Time::from_flicks(moment));
        }
    }

    /// Whether the time of the film that plays can begin to count, or does already. The first
    /// pictures can take long, as long as the card has to get ready for what is in them. So after
    /// a slow first one the next one is drawn too, and when both are done the film begins. Its sounds
    /// would not wait for a picture. To be asked with every picture of the screen.
    pub fn rehearsed(&mut self, now: Time) -> bool {
        if !self.play.rehearses() {
            return true;
        }
        if self.unfinished() > 0 {
            return false;
        }
        let film = self.play.film();
        let frames = film.and_then(|film| {
            let look = |project: &Project, _: &[_]| FilmFrames::of(project, film).ok();
            self.drag.look(Arc::make_mut(&mut self.project), look)
        });
        if let Some((film, frames)) = film.zip(frames)
            && let Some(next) = self
                .play
                .rehearse(frames.rate, frames.frames, self.clock.at(now))
        {
            // What is on screen in the end is the first one again.
            for n in [next, self.play.frame()] {
                let mut is = self.film_moment(film, n, None);
                self.show_film_moment(is.as_mut());
            }
            return false;
        }
        self.play.rehearsed(self.clock.at(now));
        true
    }

    /// Which moment of the film that plays is heard when, by what the device counts. `null`
    /// when nothing plays, or too fast for that.
    ///
    /// ```json
    /// {"film":"fi_…", "device":12.5, "from":144000, "speed":1, "again":[96000,192000], "end":480000}
    /// ```
    ///
    /// At the second `device` the sample `from` of the film is heard, for a rate of so many
    /// samples in a second. It is `null` as long as the film did not begin, or without a device.
    /// `again` is `null`, or the first sample of what comes again and again and the one after its
    /// last one. At `end` the film is over.
    pub fn course(&mut self, rate: u32) -> String {
        line(&self.course_of(rate).unwrap_or(Json::from(Is::Nothing)))
    }

    fn course_of(&mut self, rate: u32) -> Option<Json> {
        let most = self.project.usual.work().play.heard;
        let film = self.play.film()?;
        let frames = FilmFrames::of(&self.project, film).ok()?;
        let is = self.play.course(frames.rate, frames.frames)?;
        if is.speed.abs() > most {
            return None;
        }
        let sample = |frame: i64| {
            let at = frames.rate.start_of(frame).flicks();
            i128::from(at) as f64 * f64::from(rate) / FLICKS_PER_SECOND as f64
        };
        let device = is.since.zip(self.clock.ahead()).map(|(since, ahead)| {
            since.flicks().saturating_sub(ahead.flicks()) as f64 / FLICKS_PER_SECOND as f64
        });
        // From behind it begins with the end of the frame.
        let from = is.from + i64::from(is.speed < 0.0);
        let again = is.again.map(|(first, last)| {
            let ends = [first, last + 1].map(|frame| sample(frame).write());
            Json::from(Is::List(ends.to_vec()))
        });
        Some(object([
            ("film", text(film)),
            ("device", device.write()),
            ("from", sample(from).write()),
            ("speed", is.speed.write()),
            ("again", again.unwrap_or(Json::from(Is::Nothing))),
            ("end", sample(frames.frames).write()),
        ]))
    }

    /// Shows the frame of the film that plays at `now`, by any clock that only goes forward.
    /// Asked for every picture of the screen, the film goes as fast as it should, and frames
    /// that there is no time for are left out. Gives nothing as long as the picture stays, and
    /// else what is there now, as JSON: see `run`.
    pub fn play_on(&mut self, now: Time) -> Option<String> {
        if !self.play.playing() {
            return None;
        }
        // All views leave out the same frames, or they would show different moments.
        let stands = self.stands();
        let unfinished = if stands { 0 } else { self.unfinished() };
        let time = self.clock.at(now);
        let next = self.next_moment(time, unfinished);
        let Played(mut is) = match next {
            None if self.soon && unfinished == 0 => {
                let film = self.play.film()?;
                Played(self.film_moment(film, self.play.frame(), None))
            }
            next => next?,
        };
        self.soon = false;
        if !stands {
            self.show_film_moment(is.as_mut());
        }
        let look = shown(is.as_ref(), self.views.aspect());
        Some(line(&state(&self.play, Some(look))))
    }

    /// Something else is to be seen in the picture that is there while a film plays. The next one
    /// shows it, and when none comes soon the same one is drawn again as soon as the card has
    /// time. Were it drawn at once, many of them could hold up the film for seconds.
    pub fn show_soon(&mut self) {
        self.soon = true;
    }

    /// Whether the film is about to begin with what is on the screen already. To draw that once
    /// more would only hold up the frames after it.
    fn stands(&mut self) -> bool {
        let still = self.still.take().filter(|_| self.play.begins());
        still.zip(self.play.film()).is_some_and(|(still, film)| {
            let is = self.film_moment(film, self.play.frame(), None);
            is.is_some_and(|is| is.at.moment == still)
        })
    }

    /// What the film that plays shows at `now`, when it is something else than before.
    /// `unfinished` is how many pictures the card still works on.
    fn next_moment(&mut self, now: Time, unfinished: u32) -> Option<Played> {
        // Two are enough to keep it busy. The clock goes on, so what this leaves out counts.
        if unfinished >= 2 {
            return None;
        }
        let film = self.play.film().filter(|_| self.play.playing())?;
        let frames = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                FilmFrames::of(project, film).ok()
            });
        let Some(frames) = frames.filter(|all| all.frames > 0) else {
            self.play.stop();
            return Some(Played(None));
        };
        let tick = self.play.tick(frames.rate, frames.frames, now)?;
        Some(Played(
            tick.show.and_then(|n| self.film_moment(film, n, None)),
        ))
    }
}

/// Does one of these and says how it is then. `t` is a moment of the film in flicks.
///
/// ```json
/// {"name":"play.toggle", "args":{"film":"fi_…"}}
/// {"name":"play.seek", "args":{"film":"fi_…", "t":1764000000}}
/// {"name":"play.shuttle", "args":{"film":"fi_…", "rate":-2}}
/// {"name":"play.setRange", "args":{"film":"fi_…", "from":1764000000, "to":3528000000}}
/// {"name":"play.loop", "args":{"on":true}}
/// {"name":"play.stop"}
/// {"film":"fi_…", "at":60, "playing":true, "missed":0, "rate":1, "from":null, "to":null, "again":false}
/// ```
///
/// `at` is the number of the frame, and `missed` how many had to be left out since it began to
/// play. While it plays, everything new on screen is told in the same words, with `look` for
/// what that is: see `film::shown`. It is `null` when there is nothing new and it only stopped.
fn run(
    play: &mut Play,
    speeds: &Playing,
    command: &str,
    frames_of: impl FnOnce(FilmId) -> Result<FilmFrames, Refusal>,
) -> Result<Json, Refusal> {
    let (name, args) = read(command)?;
    if name == "play.stop" {
        args.end()?;
        play.stop();
        return Ok(state(play, None));
    }
    if name == "play.loop" {
        let on = Loop::read(args)?.on.unwrap_or(!play.again());
        play.set_again(on);
        return Ok(state(play, None));
    }
    let (film, does) = match name.as_str() {
        "play.toggle" => (Toggle::read(args)?.film, Does::Toggle),
        "play.seek" => {
            let Seek { film, t } = Seek::read(args)?;
            (film, Does::Seek(t))
        }
        "play.shuttle" => {
            let Shuttle { film, rate } = Shuttle::read(args)?;
            let [least, most] = [speeds.slowest, speeds.fastest];
            if !(least..=most).contains(&rate.abs()) {
                let why = format!(
                    "\"rate\" is {rate}, which is not from {least} to {most}, or the same below 0"
                );
                return Err(Refusal::range(why));
            }
            (film, Does::Shuttle(rate))
        }
        "play.setRange" => {
            let SetRange { film, from, to } = SetRange::read(args)?;
            if from.zip(to).is_some_and(|(from, to)| from > to) {
                return Err(Refusal::bad("\"from\" is later than \"to\""));
            }
            (film, Does::Choose(Range { from, to }))
        }
        _ => {
            let there = "play.toggle, play.shuttle, play.seek, play.setRange, play.loop, play.stop";
            let why = format!("there is no \"{name}\" for what plays, only {there}");
            return Err(Refusal::bad(why));
        }
    };
    let all = frames_of(film)?;
    if all.frames <= 0 {
        return Err(Refusal::bad("the film has no frame"));
    }
    match does {
        Does::Toggle => play.toggle(film, all.rate, all.frames),
        Does::Shuttle(speed) => play.shuttle(film, all.rate, all.frames, speed),
        Does::Seek(to) => play.seek(film, all.rate.frame_at(to).clamp(0, all.frames - 1)),
        Does::Choose(range) => play.set_range(film, range),
    }
    Ok(state(play, None))
}

/// What is done with a film, once it is known that it has a frame.
enum Does {
    Toggle,
    Shuttle(f64),
    Seek(Time),
    Choose(Range),
}

/// How it is now, and what is new on screen when that is asked for.
pub fn state(play: &Play, look: Option<Json>) -> Json {
    let Range { from, to } = play.range(play.film());
    let mut all = vec![
        ("film".into(), or_nothing(play.film())),
        ("at".into(), play.frame().write()),
        ("playing".into(), Is::Bool(play.playing()).into()),
        ("missed".into(), play.missed().write()),
        ("rate".into(), play.speed().write()),
        ("from".into(), from.write()),
        ("to".into(), to.write()),
        ("again".into(), Is::Bool(play.again()).into()),
    ];
    all.extend(look.map(|look| ("look".into(), look)));
    Is::Object(all).into()
}
