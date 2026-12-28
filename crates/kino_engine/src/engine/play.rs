//! Playing a film. It changes nothing in the project and leaves no step to take back.

use std::sync::Arc;

use kino_commands::Refusal;
use kino_commands::others::{Seek, Toggle};
use kino_document::{Field, FilmId, Is, Json, Project};
use kino_evaluate::{FilmFrames, FilmMoment};
use kino_math::Time;
use kino_session::Play;

use super::Engine;
use crate::answer::{line, refused};
use crate::ask::read;
use crate::film::{frames_of, shown};
use crate::outline::or_nothing;

#[cfg(test)]
#[path = "play_tests.rs"]
pub(super) mod tests;

/// What a film that plays shows next. Nothing when it only stopped.
struct Played(Option<FilmMoment>);

impl Engine {
    /// Starts, moves or stops the film that plays, and says how it is then. That is no change
    /// of the project, so it is in no history. Both are JSON: see `run`.
    pub fn play(&mut self, command: &str) -> String {
        let done = run(&mut self.play, command, |film| {
            let look = |project: &Project, _: &[_]| frames_of(project, film).map(|(_, all)| all);
            self.drag.look(Arc::make_mut(&mut self.project), look)
        });
        line(&done.unwrap_or_else(refused))
    }

    /// What a sound device counts at `now`, or `None` when none counts. As long as one does, a
    /// film that plays stays with what is heard, however that and the computer count apart.
    pub fn heard(&mut self, device: Option<Time>, now: Time) {
        self.clock.heard(device, now);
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
        let Played(mut is) = self.next_moment(time, unfinished)?;
        if !stands {
            self.show_film_moment(is.as_mut());
        }
        let look = shown(is.as_ref(), self.views.aspect());
        Some(line(&state(&self.play, Some(look))))
    }

    /// Whether the film is about to begin with what is on the screen already. To draw that once
    /// more would only hold up the frames after it.
    fn stands(&mut self) -> bool {
        let still = self.still.take().filter(|_| self.play.begins());
        still.zip(self.play.film()).is_some_and(|(still, film)| {
            let is = self.film_moment(film, self.play.frame());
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
        Some(Played(tick.show.and_then(|n| self.film_moment(film, n))))
    }
}

/// Does one of these and says how it is then. `t` is a moment of the film in flicks.
///
/// ```json
/// {"name":"play.toggle", "args":{"film":"fi_…"}}
/// {"name":"play.seek", "args":{"film":"fi_…", "t":1764000000}}
/// {"name":"play.stop"}
/// {"film":"fi_…", "at":60, "playing":true, "missed":0}
/// ```
///
/// `at` is the number of the frame, and `missed` how many had to be left out since it began to
/// play. While it plays, everything new on screen is told in the same words, with `look` for
/// what that is: see `film::shown`. It is `null` when there is nothing new and it only stopped.
fn run(
    play: &mut Play,
    command: &str,
    frames_of: impl FnOnce(FilmId) -> Result<FilmFrames, Refusal>,
) -> Result<Json, Refusal> {
    let (name, args) = read(command)?;
    if name == "play.stop" {
        args.end()?;
        play.stop();
        return Ok(state(play, None));
    }
    let (film, to) = match name.as_str() {
        "play.toggle" => (Toggle::read(args)?.film, None),
        "play.seek" => {
            let Seek { film, t } = Seek::read(args)?;
            (film, Some(t))
        }
        _ => {
            let there = "play.toggle, play.seek, play.stop";
            let why = format!("there is no \"{name}\" for what plays, only {there}");
            return Err(Refusal::bad(why));
        }
    };
    let all = frames_of(film)?;
    if all.frames <= 0 {
        return Err(Refusal::bad("the film has no frame"));
    }
    match to {
        None => play.toggle(film, all.rate, all.frames),
        Some(to) => play.seek(film, all.rate.frame_at(to).clamp(0, all.frames - 1)),
    }
    Ok(state(play, None))
}

/// How it is now, and what is new on screen when that is asked for.
pub fn state(play: &Play, look: Option<Json>) -> Json {
    let mut all = vec![
        ("film".into(), or_nothing(play.film())),
        ("at".into(), play.frame().write()),
        ("playing".into(), Is::Bool(play.playing()).into()),
        ("missed".into(), play.missed().write()),
    ];
    all.extend(look.map(|look| ("look".into(), look)));
    Is::Object(all).into()
}
